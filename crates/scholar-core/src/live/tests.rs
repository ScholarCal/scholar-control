use super::*;
use serde_json::json;
use std::thread::{self, JoinHandle};
use tiny_http::{Header, Response, Server};

fn moment(text: &str) -> Moment {
    text.parse().unwrap()
}
fn start() -> Moment {
    moment("2026-12-22T09:00:00-05:00")
}
fn end() -> Moment {
    moment("2026-12-22T15:00:00Z")
}
fn row() -> Value {
    json!({"id":"one","title":"Lab","start_time":utc(start()),"end_time":utc(end())})
}
fn request() -> EventRequest {
    EventRequest::new("Lab".into(), start(), end(), Some("Hall".into())).unwrap()
}

struct Call {
    method: String,
    path: String,
    body: Value,
}
fn fake(access: Access, replies: Vec<(u16, String)>) -> (LiveCalendar, JoinHandle<Vec<Call>>) {
    let server = Server::http("127.0.0.1:0").unwrap();
    let base = format!("http://{}/api/public/v1", server.server_addr());
    let session = Session::default();
    let token = format!("sc-{}", Uuid::new_v4());
    session.connect(token.clone(), access).unwrap();
    let calendar = LiveCalendar {
        session,
        client: client_builder()
            .no_proxy()
            .timeout(Duration::from_secs(3))
            .build()
            .unwrap(),
        base: base.clone(),
    };
    let handle = thread::spawn(move || {
        let mut calls = vec![];
        for (status, body) in replies {
            let mut req = server
                .recv_timeout(Duration::from_secs(4))
                .unwrap()
                .expect("request");
            assert!(
                req.headers().iter().any(|h| h.field.equiv("Authorization")
                    && h.value.as_str() == format!("Bearer {token}"))
            );
            let mut data = String::new();
            req.as_reader().read_to_string(&mut data).unwrap();
            calls.push(Call {
                method: req.method().to_string(),
                path: req.url().into(),
                body: if data.is_empty() {
                    Value::Null
                } else {
                    serde_json::from_str(&data).unwrap()
                },
            });
            let mut response =
                Response::from_string(body.replace("ECHO", &token)).with_status_code(status);
            if status == 302 {
                response
                    .add_header(Header::from_bytes("Location", format!("{base}/redirect")).unwrap())
            }
            req.respond(response).unwrap();
        }
        calls
    });
    (calendar, handle)
}

#[test]
fn sorted_local_events_and_availability() {
    let mut late = row();
    late["start_time"] = json!("2026-12-22T14:20:00Z");
    late["title"] = Value::Null;
    let mut early = row();
    early["id"] = json!("x\r\u{9b}y");
    early["calendar_id"] = json!("business");
    early["title"] = json!("L\u{1b}ab\nECHO");
    let body =
        json!({"success":true,"data":[late,early],"truncated":true,"connected_partial":true})
            .to_string();
    let (c, h) = fake(Access::ReadOnly, vec![(200, body.clone()), (200, body)]);
    let rows = c.list_events(start(), end()).unwrap();
    assert!(rows.truncated && rows.connected_partial);
    assert_eq!(rows.events[0].start, start());
    assert_eq!(rows.events[0].calendar_id.as_deref(), Some("business"));
    assert_eq!(rows.events[1].calendar_id, None);
    assert!(rows.events[0].title == "Lab[redacted]" && rows.events[0].id == "xy");
    assert_eq!(rows.events[1].title, "(untitled)");
    assert_eq!(c.availability(start(), end()).unwrap(), rows);
    let calls = h.join().unwrap();
    for (call, path) in calls.iter().zip(["events", "calendar/availability"]) {
        assert_eq!(call.method, "GET");
        assert_eq!(
            call.path,
            format!(
                "/api/public/v1/{path}?start=2026-12-22T14%3A00%3A00Z&end=2026-12-22T15%3A00%3A00Z"
            )
        );
    }
}

#[test]
fn conflict_force_and_replay() {
    let conflict = json!({"conflicts":[row(),row()]}).to_string();
    let created = json!({"success":true,"data":row()}).to_string();
    let (mut c, h) = fake(
        Access::ReadWrite,
        vec![(409, conflict), (201, created.clone()), (200, created)],
    );
    let r = request();
    let Err(Error::Conflict(events)) = c.create_event(&r, false) else {
        panic!("expected conflict")
    };
    assert_eq!(events.len(), 2);
    let event = c.create_event(&r, true).unwrap();
    assert_eq!(event, events[0]);
    assert_eq!(c.create_event(&r, true).unwrap(), event);
    let calls = h.join().unwrap();
    for (i, call) in calls.iter().enumerate() {
        assert_eq!(call.method, "POST");
        assert_eq!(call.path, "/api/public/v1/events");
        assert_eq!(
            call.body,
            json!({"title":"Lab","location":"Hall","start_time":utc(start()),"end_time":utc(end()),"force":i!=0,"idempotency_key":r.idempotency_key})
        );
    }
}

#[test]
fn transient_retry_omits_empty_location() {
    let (mut c, h) = fake(
        Access::ReadWrite,
        vec![
            (503, String::new()),
            (201, json!({"success":true,"data":row()}).to_string()),
        ],
    );
    let r = EventRequest::new("Lab".into(), start(), end(), Some(String::new())).unwrap();
    assert_eq!(c.create_event(&r, false), Err(Error::Http(503)));
    c.create_event(&r, false).unwrap();
    let calls = h.join().unwrap();
    assert_eq!(calls[0].body, calls[1].body);
    assert!(calls[0].body.get("location").is_none());
    assert_ne!(r.idempotency_key, request().idempotency_key);
}

#[test]
fn usage_is_top_level() {
    let body = json!({"success":true,"tier":{"key":"free","name":"Fr\nee","plan":"free"},
        "week":{"start":utc(start()),"reset_at":utc(end()),"resets":"Monday 00:00 UTC"},
        "allowances":[{"feature":"notes_created","period":"unlimited","used":2,"remaining":null,"limit":null,"reset_at":null,"unlimited":true}],
        "capabilities":{"knowledge_search":true},"upgrade":null,"plans":[]});
    let (c, h) = fake(Access::ReadOnly, vec![(200, body.to_string())]);
    let report = c.usage().unwrap();
    assert_eq!(report.tier.name, "Free");
    assert_eq!(report.allowances[0].used, 2);
    assert_eq!(h.join().unwrap()[0].path, "/api/public/v1/usage");
}

#[test]
fn rejected_key_disconnects_shared_session() {
    let (c, h) = fake(Access::ReadOnly, vec![(401, "ECHO".into())]);
    let session = c.session.clone();
    assert_eq!(c.usage().unwrap_err(), Error::InvalidKey);
    assert!(!session.is_connected());
    assert_eq!(c.usage().unwrap_err(), Error::Disconnected);
    h.join().unwrap();
}

#[test]
fn missing_scope_stops_writes() {
    let (mut c, h) = fake(Access::ReadOnly, vec![(403, "ECHO".into())]);
    assert_eq!(
        c.create_event(&request(), true),
        Err(Error::MissingScope("agent:write"))
    );
    assert_eq!(c.usage().unwrap_err(), Error::MissingScope("agent:read"));
    assert_eq!(h.join().unwrap()[0].method, "GET");
    let (mut c, h) = fake(Access::ReadWrite, vec![(403, "ECHO".into())]);
    assert_eq!(
        c.create_event(&request(), false),
        Err(Error::MissingScope("agent:write"))
    );
    h.join().unwrap();
    assert_eq!(
        c.create_event(&request(), true),
        Err(Error::MissingScope("agent:write"))
    );
}

#[test]
fn rate_limit_bad_json_and_redirect() {
    let (c, h) = fake(
        Access::ReadOnly,
        vec![
            (429, "ECHO".into()),
            (200, "{ECHO".into()),
            (200, "{}".into()),
            (302, String::new()),
        ],
    );
    for expected in [
        Error::RateLimited,
        Error::BadResponse,
        Error::BadResponse,
        Error::Http(302),
    ] {
        assert_eq!(c.usage().unwrap_err(), expected);
    }
    h.join().unwrap();
}

#[test]
fn offline_and_https_only() {
    let (mut c, h) = fake(Access::ReadOnly, vec![]);
    h.join().unwrap();
    assert_eq!(c.usage().unwrap_err(), Error::Network);
    let local = c.base;
    c = LiveCalendar::new(c.session).unwrap();
    assert_eq!(c.base, "https://scholarcal.com/api/public/v1");
    c.base = local;
    assert!(c.client.get(&c.base).send().unwrap_err().is_builder());
}

#[test]
fn retries_report_running_reused_and_deleted_bookings() {
    let (mut c, h) = fake(
        Access::ReadWrite,
        vec![
            (
                409,
                json!({"error":"busy","code":"COMMAND_IN_PROGRESS"}).to_string(),
            ),
            (
                409,
                json!({"error":"reused","code":"IDEMPOTENCY_KEY_REUSED"}).to_string(),
            ),
            (
                200,
                json!({"success":true,"idempotent":true,"data":null}).to_string(),
            ),
        ],
    );
    let r = request();
    for expected in [Error::InProgress, Error::Http(409), Error::EventGone] {
        assert_eq!(c.create_event(&r, false), Err(expected));
    }
    h.join().unwrap();
}
mod calendars;
mod planning;
