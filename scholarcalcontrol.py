# CEN3062C 042 12643
# Assignment 3
# Author: Ethan Risden
# Date: August 1, 2026
# Description: This program is a booking system meant to build on top of the scholarcal.com 
# API, reference: https://scholarcal.com/docs, ScholarCal is a robust AI agentic scheduling
# and communication layer. This program utilizes the scholarcal.com API to authenticate
# (login) to the server, then create and view calendar events. It specifically checks if an 
# ScholarCal API-Key is available as that is what authenticates programatic requests to the server
# This program is designed to be a framework extendable into other modular calendar workflows,
# such as automating the scheduling of events, meetings, or scheduling in API based products.
# To get the best use of this program, connect to scholarcal.com using the first option, (and
# start using scholarcal obviously). Then try scheduling events using option 4, finally, view
# events using options 2 or 3. Upon authenticating to your scholarcal account, generate an API
# key and paste it in the terminal window. If you skip the first option the program still runs,
# using a small set of preview events so that nothing needs to be installed or signed up for.
# The three design patterns used in this program are Singleton, Adapter, and Observer; Command
# is also implemented for the menu. The Singleton is a creational pattern, and in ScholarCalSession
# it keeps exactly one authenticated session for the whole program, so the API key lives in one
# place instead of being passed around and duplicated. The Adapter is a structural pattern, and in
# CalendarPort with LiveScholarCalAdapter and FakeScholarCalAdapter it hides the fact that
# ScholarCal speaks HTTP and ISO-8601 text, so the rest of the program only handles Event objects
# and can run against the real API or a set of preview events without changing. The Observer is a
# behavioral pattern, and in BookingSubject with TerminalNotifier and AuditLogObserver it lets a
# booking announce itself, so printing a confirmation and writing the audit log stay separate from
# the scheduling code. Command is a fourth pattern, also behavioral, and it turns every menu choice
# into its own class so the menu loop can run any of them without knowing what they do. principle,
# It is worth mentioning that scholarcal.com is my app, built entirely by me, so it is safe to connect to
# Join the future of scheduling! Connect your agents 🤖
# Hint: try connecting your Google, Outlook calendars, or copy your Canvas calendars 
# ics link, and paste it in Settings -> Integrations or Settings -> Calendar Feed.

import json
import os
import urllib.error
import urllib.parse
import urllib.request
import webbrowser
from abc import ABC, abstractmethod
from datetime import datetime, timedelta, timezone

def load_env_file():
    """Read SCHOLARCAL_API_KEY out of a .env file next to this program."""
    # Written by hand rather than with python-dotenv so the program needs no
    # pip install. A missing file is normal and simply means no key is stored.
    path = os.path.join(os.path.dirname(os.path.abspath(__file__)), ".env")
    if not os.path.isfile(path):
        return
    with open(path) as handle:
        for line in handle:
            if "=" in line and not line.strip().startswith("#"):
                name, value = line.split("=", 1)
                # setdefault so a real environment variable still wins.
                os.environ.setdefault(name.strip(), value.strip().strip("\"'"))


class ScholarCalError(Exception):
    """Any failure talking to ScholarCal."""


class InvalidApiKey(ScholarCalError):
    """ScholarCal rejected the stored key (HTTP 401): revoked, expired or wrong."""


class ScheduleConflict(ScholarCalError):
    """The requested slot overlaps an existing event (HTTP 409)."""

    def __init__(self, conflicts):
        """conflicts is a list of readable lines describing what is in the way."""
        super().__init__("That time overlaps an event already on the calendar.")
        self.conflicts = conflicts



# An event that already exists on the calendar. Kept separate from
# EventRequest because this one has an id: the server has assigned it.
class Event:
    """One booked calendar event."""

    def __init__(self, id, title, start, end):
        """Store the event. start and end are datetime objects, never text."""
        self.id = id
        self.title = title
        self.start = start
        self.end = end

    def duration_minutes(self) -> int:
        """How many minutes long the event is."""
        return int((self.end - self.start).total_seconds() / 60)

    def __str__(self) -> str:
        """One readable line for the terminal, used every time we print an event."""
        start = self.start.strftime("%a %b %d  %I:%M %p")
        end = self.end.strftime("%I:%M %p")
        return f"[{self.id}] {start} - {end}  ({self.duration_minutes()} min)  {self.title}"


# An event we WANT to create. It has no id, because nothing exists yet.
# Keeping the two apart means an unsaved event can never be mistaken for a
# saved one.
class EventRequest:
    """A request to book a new event."""

    def __init__(self, title: str, start: datetime, end: datetime, location=None):
        """Store what the user asked for. location is optional."""
        self.title = title
        self.start = start
        self.end = end
        self.location = location


# SINGLETON PATTERN (Creational)
#
# Problem: the API key is needed by every part of the program, but there must
# only ever be one authenticated session. Passing it around by hand invites
# two half-connected copies.
#
# Idea: the class itself owns the single instance and hands it back to anyone
# who asks for one.
class ScholarCalSession:
    BASE_URL = "https://scholarcal.com"
    _instance = None

    # __new__ decides WHICH object you get back. The first call builds one and
    # caches it on the class; every later call returns that same cached
    # object, so the whole program shares one session.
    def __new__(cls):
        if cls._instance is None:
            cls._instance = super().__new__(cls)
            # Runs exactly once. `cls._instance._api_key` sets an attribute ON
            # the new object; a bare `_api_key = None` would only make a local.
            cls._instance._api_key = None
        return cls._instance

    # State arrives through connect(), never through __init__. Python calls
    # __init__ on every ScholarCalSession() even when __new__ returned the
    # cached instance, so an __init__ that stored the key would wipe it on the
    # second call. This is the pattern's main limitation: one instance is
    # guaranteed, one initialisation is not.
    def connect(self, api_key):
        """Store the key after checking it looks like a ScholarCal key."""
        if not api_key or not api_key.startswith("sc-"):
            raise ValueError(
                "Invalid ScholarCal API key: keys start with 'sc-'. "
                "Generate one at https://scholarcal.com/settings"
            )
        self._api_key = api_key

    def connect_interactive(self):
        """
        Open ScholarCal's settings page and wait for the user to paste a key.

        ScholarCal has no endpoint that mints API keys. Key creation needs a
        signed-in browser session, because a key able to create keys would be
        a privilege escalation. So this hands off to the browser.
        """
        url = f"{self.BASE_URL}/settings"
        print(f"\n  Opening {url} in your browser.")
        print("  Sign in there, or make a free account if you do not have one yet.")
        print("  On that page open the API Keys tab, click Generate, and copy the key.")
        print("  It begins with 'sc-' and ScholarCal only shows it once.")
        print("  Then come back to this window and paste it below.")
        print("  Some terminals do not show pasted text, so press Enter either way.")
        try:
            webbrowser.open(url)
        except Exception:
            print(f"  Your browser did not open. Go to {url} yourself.")

        key = input("\n  Paste your key here (or press Enter to skip): ").strip()
        if not key:
            print("  Staying disconnected. Preview data only.")
            return False
        self.connect(key)           # raises ValueError if it is not an sc- key
        return True

    def save_key_to_env_file(self, filename: str = ".env") -> str:
        """
        Write the key to a .env beside this script so the next run picks it up
        automatically. Kept next to the program rather than in a shared
        location so it stays scoped to this app, and chmod 600 so only this
        user can read it.
        """
        if not self.is_connected():
            raise ScholarCalError("Nothing to save. Connect first.")

        path = os.path.join(os.path.dirname(os.path.abspath(__file__)), filename)
        keep = []
        if os.path.isfile(path):                       # preserve any other settings
            with open(path) as handle:
                keep = [l for l in handle if not l.strip().startswith("SCHOLARCAL_API_KEY")]

        with open(path, "w") as handle:
            handle.writelines(keep)
            handle.write(f"SCHOLARCAL_API_KEY={self._api_key}\n")
        os.chmod(path, 0o600)                          # owner read/write only

        print(f"  Saved to {path} (permissions 600).")
        print("  This file holds a live credential. Keep it out of git.")
        return path

    # The only place in this program that knows how ScholarCal wants
    # credentials. Adapters call this instead of touching the key.
    def auth_header(self):
        """The Authorization header every request to ScholarCal needs."""
        if not self.is_connected():
            # A ScholarCalError (not RuntimeError) so the menu loop's single
            # handler catches it and prints a hint instead of crashing.
            raise ScholarCalError("Not connected to ScholarCal. Use option 1 to sign in.")
        return {"Authorization": f"Bearer {self._api_key}"}

    def disconnect(self):
        """
        Forget the stored key.

        Called when ScholarCal rejects it, so the program stops claiming a
        connection it does not have and falls back to demonstration data.
        """
        self._api_key = None

    def is_connected(self):
        """True once a key has been stored. This alone decides live or preview."""
        return self._api_key is not None

# ADAPTER PATTERN (Structural)
#
# Problem: the program wants to think in events and datetimes, but ScholarCal
# speaks HTTP, bearer tokens, ISO-8601 strings and JSON envelopes. Letting
# that vocabulary leak upward would spread it through every class.
#
# Idea: define the interface the program wants (the target), then write a
# class that translates the existing API (the adaptee) into it.
#
# CalendarPort is the target. LiveScholarCalAdapter wraps the real API;
# FakeScholarCalAdapter serves preview data. AgendaService depends only on
# CalendarPort, so choosing between them is one line in rebuild_calendar().
class CalendarPort(ABC):
    """What a calendar backend must be able to do."""

    @abstractmethod
    def list_events(self, start: datetime, end: datetime) -> list[Event]:
        """Every event that begins inside [start, end)."""

    @abstractmethod
    def create_event(self, request: EventRequest, force: bool = False) -> Event:
        """
        Book a new event and return it, now with an id and a status.
        Raises ScheduleConflict if it overlaps something and force is False.
        """


class LiveScholarCalAdapter(CalendarPort):
    """
    Wraps the real ScholarCal HTTP API.

    The only place in the program that knows about URLs, JSON, bearer tokens
    or ISO-8601 strings. Everything above it deals in Event objects and
    datetimes, and performing that translation is the Adapter's whole job.
    """

    def __init__(self, session: ScholarCalSession):
        """Hold the one session so we can ask it for the auth header."""
        self._session = session

    # Translation between our datetimes and the API's ISO-8601 strings.
    @staticmethod
    def _to_api(moment: datetime) -> str:
        """Local naive datetime -> UTC string ending in Z, which the API requires."""
        return moment.astimezone(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")

    @staticmethod
    def _from_api(text: str) -> datetime:
        """API timestamp -> local naive datetime, the only kind this app handles."""
        # fromisoformat only understands a trailing "Z" on Python 3.11+, so
        # rewrite it to the offset form every version accepts.
        if text.endswith("Z"):
            text = text[:-1] + "+00:00"
        return datetime.fromisoformat(text).astimezone().replace(tzinfo=None)

    @staticmethod
    def _to_event(row):
        """One JSON row from the API turned into one Event object."""
        return Event(
            row["id"],
            row.get("title") or "(untitled)",
            LiveScholarCalAdapter._from_api(row["start_time"]),
            LiveScholarCalAdapter._from_api(row["end_time"]),
        )

    # One place for every HTTP call.
    def _request(self, method: str, path: str, params: dict = None, body: dict = None):
        """Send one HTTP request and return the decoded JSON."""
        url = self._session.BASE_URL + path
        if params:
            url += "?" + urllib.parse.urlencode(params)

        headers = dict(self._session.auth_header())
        payload = None
        if body is not None:
            payload = json.dumps(body).encode("utf-8")
            headers["Content-Type"] = "application/json"

        request = urllib.request.Request(url, data=payload, headers=headers, method=method)
        try:
            with urllib.request.urlopen(request, timeout=15) as response:
                return json.loads(response.read().decode("utf-8"))
        except urllib.error.HTTPError as error:
            self._raise_for_status(error)
        except urllib.error.URLError as error:
            raise ScholarCalError(f"Could not reach ScholarCal: {error.reason}") from error

    @staticmethod
    def _raise_for_status(error: urllib.error.HTTPError):
        """Turn an HTTP status into an error a human can act on."""
        try:
            detail = json.loads(error.read().decode("utf-8"))
        except Exception:
            detail = {}

        if error.code == 409:
            # The API reports conflicts as raw JSON rows. Turn them into the
            # same readable lines the fake adapter produces, so calling code
            # never has to care which backend raised.
            raise ScheduleConflict(
                [str(LiveScholarCalAdapter._to_event(row)) for row in detail.get("conflicts", [])]
            )
        if error.code == 401:
            raise InvalidApiKey("ScholarCal rejected that API key. It may be revoked, expired, or mistyped.")
        if error.code == 403:
            raise ScholarCalError(f"Key is missing a required scope. {detail.get('error', '')}")
        raise ScholarCalError(f"ScholarCal returned {error.code}: {detail.get('error', error.reason)}")

    # The CalendarPort methods.
    def list_events(self, start: datetime, end: datetime) -> list[Event]:
        """Ask ScholarCal for the events in this window."""
        # Named "availability", but it returns the owner's events in the window.
        result = self._request(
            "GET",
            "/api/public/v1/calendar/availability",
            params={"start": self._to_api(start), "end": self._to_api(end)},
        )
        events = [self._to_event(row) for row in result.get("data", [])]
        return sorted(events, key=lambda e: e.start)

    def create_event(self, request: EventRequest, force: bool = False) -> Event:
        """Book the event on ScholarCal and return it with its new id."""
        body = {
            "title": request.title,
            "start_time": self._to_api(request.start),
            "end_time": self._to_api(request.end),
            "force": force,
        }
        if request.location:
            body["location"] = request.location

        row = self._request("POST", "/api/public/v1/events", body=body)["data"]
        return self._to_event(row)



class FakeScholarCalAdapter(CalendarPort):
    """
    Sample data for demonstration and testing, not a real calendar.

    It serves a fixed week from memory so the program can be run and tested
    with no API key and no network. It is not a feature of the product: the
    moment a key is supplied, every read and write goes to the real account.
    """

    def __init__(self):
        """Build the preview week once, when the adapter is created."""
        self._events = self._seed_demo_week()
        self._next_id = len(self._events) + 1

    def _seed_demo_week(self) -> list[Event]:
        """The hardcoded events shown when nobody is signed in."""
        # Built relative to TODAY, not to fixed calendar dates, so the demo
        # still has events in it whenever this file happens to be run.
        midnight = datetime.now().replace(hour=0, minute=0, second=0, microsecond=0)

        def at(day_offset, hour, minute=0):
            return midnight + timedelta(days=day_offset, hours=hour, minutes=minute)

        return [
            Event("event 1", "Feed the animals", at(0, 17), at(0, 17, 30)),
            Event("event 2", "Study for CEN3062C", at(0, 21), at(0, 22, 30)),
            Event("event 3", "Gym", at(1, 7), at(1, 8)),
            Event("event 4", "CEN3062C Lecture", at(1, 14), at(1, 15, 30)),
            Event("event 5", "Feed the animals", at(1, 17), at(1, 17, 30)),
            Event("event 6", "Advising meeting", at(3, 10), at(3, 10, 30)),
        ]

    def list_events(self, start: datetime, end: datetime) -> list[Event]:
        """The preview events that fall inside this window."""
        found = [e for e in self._events if start <= e.start < end]
        return sorted(found, key=lambda e: e.start)

    def create_event(self, request: EventRequest, force: bool = False) -> Event:
        """Add the event to the in-memory list, refusing to double book."""
        overlap = [e for e in self._events if request.start < e.end and e.start < request.end]
        if overlap and not force:
            raise ScheduleConflict([str(e) for e in overlap])
        # Same id style as the seeded events above, so a newly booked one does
        # not look like it came from somewhere else.
        event = Event(f"event {self._next_id}", request.title, request.start, request.end)
        self._next_id += 1
        self._events.append(event)
        return event




# OBSERVER PATTERN (Behavioral)
#
# Problem: booking an event should print a confirmation and write an audit
# line, and later perhaps send mail. Calling each of those from the booking
# code would tie scheduling to every side effect it happens to trigger.
#
# Idea: the subject announces that something happened; whoever cares has
# subscribed in advance and decides what it means for them.
#
# BookingSubject never imports or names a concrete observer, so a new reaction
# is one new class plus one subscribe() call, and no existing code changes.
#
# Note that the pattern only exists because there are TWO observers.
# With a single listener, all of this would be an elaborate way to call
# print(), and scheduling could simply print for itself. It is two independent
# reactions to one announcement, neither aware of the other, that makes the
# indirection worth paying for.
class Observer(ABC):
    """Anything that wants to react to calendar activity."""

    @abstractmethod
    def update(self, event_name: str, payload) -> None:
        """React to `event_name`. `payload` is whatever that event carries."""


class BookingSubject:
    """Keeps the subscriber list and broadcasts to it."""

    def __init__(self):
        """Start with nobody listening."""
        self._observers: list[Observer] = []

    def subscribe(self, observer: Observer) -> None:
        """Add a listener. Adding the same one twice would double every message."""
        if observer not in self._observers:      # subscribing twice would double every message
            self._observers.append(observer)

    def unsubscribe(self, observer: Observer) -> None:
        """Remove a listener. Removing one that is not subscribed does nothing."""
        if observer in self._observers:          # removing a non-subscriber is a no-op, not an error
            self._observers.remove(observer)

    def notify(self, event_name: str, payload) -> None:
        """Tell every listener that event_name happened."""
        # Iterate over a copy, because a failing observer is unsubscribed
        # below and mutating a list while looping over it skips entries.
        for observer in list(self._observers):
            try:
                observer.update(event_name, payload)
            except Exception as problem:
                # Without this, one broken observer would stop every observer
                # after it from being told. Drop it and carry on, so the
                # failure is reported once instead of on every booking.
                print(f"  ({type(observer).__name__} failed and was removed: {problem})")
                self.unsubscribe(observer)


class TerminalNotifier(Observer):
    """Prints a confirmation banner to the terminal."""

    def update(self, event_name: str, payload) -> None:
        """Show the user what was just booked."""
        if event_name == "event.booked":
            print(f"  [notify] Booked -> {payload}")


# The second observer. It keeps a record of everything this program booked,
# book an event, and the terminal confirmation still appears while the log 
# stops growing. One announcement, two reactions, neither knowing the other exists.
class AuditLogObserver(Observer):
    """Appends a timestamped line to a log file. Never prints."""

    def __init__(self, path=None):
        """Choose the log file, defaulting to one beside this program."""
        # Anchored to the folder holding this file, not to wherever the user
        # happened to run the command from. A bare "scholarcal_audit.log"
        # would follow the working directory and scatter logs around.
        if path is None:
            path = os.path.join(os.path.dirname(os.path.abspath(__file__)),
                                "scholarcal_audit.log")
        self.path = path

    def update(self, event_name: str, payload) -> None:
        """Append one timestamped line recording what happened."""
        # No error handling here on purpose: if the write fails, BookingSubject
        # catches it and unsubscribes this observer.
        stamp = datetime.now().isoformat(timespec="seconds")
        with open(self.path, "a") as log:        # "a" appends, creating the file if absent
            log.write(f"{stamp}  {event_name}  {payload}\n")


# Application layer: what the program actually does, in calendar terms.
class AgendaService:
    """
    The app's actual behaviour, expressed in calendar terms.

    Depends on CalendarPort, never on a concrete adapter, so it works the same
    against the live API and the offline fake. After any successful write it
    tells the BookingSubject, and stays ignorant of who is listening.
    """

    def __init__(self, calendar: CalendarPort, bookings: BookingSubject):
        """Take any CalendarPort, so this class never knows which backend it got."""
        self._calendar = calendar
        self._bookings = bookings

    @staticmethod
    def _midnight() -> datetime:
        """Today at 00:00, the starting point for both views."""
        return datetime.now().replace(hour=0, minute=0, second=0, microsecond=0)

    def today(self) -> list[Event]:
        """Everything scheduled between midnight tonight and midnight tomorrow."""
        start = self._midnight()
        return self._calendar.list_events(start, start + timedelta(days=1))

    def next_seven_days(self) -> list[Event]:
        """Everything scheduled between midnight tonight and seven days later."""
        start = self._midnight()
        return self._calendar.list_events(start, start + timedelta(days=7))

    def schedule(self, request: EventRequest, force: bool = False) -> Event:
        """Book the event, then announce it so the observers can react."""
        event = self._calendar.create_event(request, force=force)
        self._bookings.notify("event.booked", event)
        return event



# COMMAND PATTERN (Behavioral), one class per menu option.
#
# Problem: a menu loop grows an if/elif chain that has to be edited every time
# an option is added, and every branch needs its own error handling.
#
# Idea: wrap each action in an object with a common execute() method, so the
# caller dispatches without knowing what any of them do.
#
# TerminalApp looks an option up by key and calls execute(). Adding an option
# is a class plus one dictionary entry, and because they share an interface a
# single try/except in run() covers all of them.
class MenuOption(ABC):
    """One thing the user can choose from the menu."""

    label = "option"

    @abstractmethod
    def execute(self, app: "TerminalApp") -> None:
        """Do this menu item's work."""


class ConnectOption(MenuOption):
    """Sign in, then rebuild the calendar so it points at the real API."""

    label = "Connect to your ScholarCal account"

    def execute(self, app):
        if not app.session.connect_interactive():
            return
        app.rebuild_calendar()

        # A key that merely looks right is not a working key. One cheap read
        # proves it before the program claims to be connected or offers to
        # write it to disk.
        try:
            app.agenda.today()
        except InvalidApiKey as problem:
            app.session.disconnect()
            app.rebuild_calendar()
            print(f"  {problem}")
            print("  Still not connected. Check the key and try option 1 again.")
            return

        print("  Connected. You are now working against your real calendar.")
        if input("  Remember this key on this machine? [y/N]: ").strip().lower() == "y":
            app.session.save_key_to_env_file()


class TodayOption(MenuOption):
    """Print today's events."""

    label = "View today's events"

    def execute(self, app):
        app.print_events("Today", app.agenda.today())


class WeekOption(MenuOption):
    """Print the next seven days of events."""

    label = "View the next 7 days"

    def execute(self, app):
        app.print_events("Next 7 days", app.agenda.next_seven_days())


class ScheduleOption(MenuOption):
    """Ask the user for event details, then book it."""

    label = "Schedule an event"

    def execute(self, app):
        if not app.connected:
            print("\n  Not connected to ScholarCal. This booking will go into the"
                  " demonstration data only,")
            print("  and will be gone when the program closes."
                  " Use option 1 to book on your real calendar.")
        title = input("  Title: ").strip()
        if not title:
            print("  Cancelled. A title is required.")
            return

        day = input("  Date (YYYY-MM-DD, blank = today): ").strip()
        clock = input("  Start time (HH:MM, 24-hour): ").strip()
        minutes = input("  Duration in minutes [60]: ").strip() or "60"

        try:
            date_part = datetime.strptime(day, "%Y-%m-%d").date() if day else datetime.now().date()
            hour, minute = (int(piece) for piece in clock.split(":"))
            start = datetime.combine(date_part, datetime.min.time()).replace(hour=hour, minute=minute)
            end = start + timedelta(minutes=int(minutes))
        except (ValueError, TypeError):
            print("  Cancelled. Could not read that date or time.")
            return

        request = EventRequest(title, start, end, location=input("  Location (optional): ").strip() or None)
        try:
            app.agenda.schedule(request)
        except ScheduleConflict as clash:
            print(f"  {clash}")
            for line in clash.conflicts:
                print(f"    conflicts with {line}")
            if input("  Book it anyway? [y/N]: ").strip().lower() == "y":
                app.agenda.schedule(request, force=True)
            else:
                print("  Not booked.")


class QuitOption(MenuOption):
    """Stop the menu loop."""

    label = "Quit"

    def execute(self, app):
        app.running = False
        print("  Goodbye.")


class TerminalApp:
    """The menu loop. Owns the wiring; the options own the behaviour."""

    def __init__(self):
        """Wire the program together: session, observers, calendar and menu."""
        self.session = ScholarCalSession()
        self.bookings = BookingSubject()
        self.bookings.subscribe(TerminalNotifier())
        self.bookings.subscribe(AuditLogObserver())

        self.running = True
        self.rebuild_calendar()

        self.options = {
            "1": ConnectOption(),
            "2": TodayOption(),
            "3": WeekOption(),
            "4": ScheduleOption(),
            "0": QuitOption(),
        }

    def rebuild_calendar(self):
        """
        Choose the backend for the current auth state. This is the Adapter
        pattern paying off: one line decides between a live HTTPS backend and
        an in-memory one, and nothing above this method can tell the
        difference.

        The app is login first. Once connected, every read and write is real.
        The fake exists only so someone without an account can still see how
        the program behaves.
        """
        self.connected = self.session.is_connected()
        calendar = LiveScholarCalAdapter(self.session) if self.connected else FakeScholarCalAdapter()
        self.agenda = AgendaService(calendar, self.bookings)

    def print_events(self, heading: str, events: list[Event]):
        """Print a titled list of events, saying so when they are not real."""
        if not self.connected:
            # Said on every listing, not just once at startup, so the events
            # below can never be mistaken for the user's own calendar.
            print("\n  Not connected to ScholarCal. The events below are"
                  " demonstration data, not your calendar.")
            print("  Use option 1 to sign in and see your real events.")
        underline = "-" * len(heading)
        print(f"\n  {heading}\n  {underline}")
        if not events:
            print("  (nothing scheduled)")
        for event in events:
            print(f"  {event}")

    def run(self):
        """Show the menu over and over until the user quits."""
        print(f"\n  ScholarCal Control, a terminal client for {self.session.BASE_URL}")
        while self.running:
            banner = "CONNECTED to your ScholarCal account" if self.connected \
                else "NOT CONNECTED - demonstration data only"
            print(f"\n  [{banner}]")
            for key, option in self.options.items():
                print(f"    {key}. {option.label}")
            try:
                choice = input("\n  Choose: ").strip()
            except (EOFError, KeyboardInterrupt):
                # Ctrl-D, Ctrl-C, or piped input running out.
                print("\n  Goodbye.")
                self.running = False
                continue

            option = self.options.get(choice)
            if option is None:
                print("  No such option.")
                continue
            try:
                option.execute(self)
            except InvalidApiKey as problem:
                # Caught before ScholarCalError below, because it is a subclass
                # of it and needs different handling: stop pretending we are
                # connected rather than reporting the same failure every time.
                print(f"  {problem}")
                self.session.disconnect()
                self.rebuild_calendar()
                print("  Returned to demonstration data. Use option 1 to sign in again.")
            except (ScholarCalError, ValueError) as problem:
                # One handler for every command, because they share an interface.
                print(f"  {problem}")
            except (EOFError, KeyboardInterrupt):
                print("\n  Cancelled.")


def main():
    load_env_file()
    session = ScholarCalSession()
    stored_key = os.environ.get("SCHOLARCAL_API_KEY")
    if stored_key:
        try:
            session.connect(stored_key)
        except ValueError as problem:
            print(f"  Ignoring SCHOLARCAL_API_KEY: {problem}")
    TerminalApp().run()


if __name__ == "__main__":
    main()
