use super::*;

#[test]
fn directory_and_availability_use_only_public_calendar_routes() {
    let directory = json!({"success":true,"data":[
        {"id":"personal","name":"Personal","role":"owner","color":null},
        {"id":"work","name":"Business\nECHO","role":"viewer","color":"#3377aa",
         "writable":false,"affects_availability":true},
    ]});
    let updated = json!({"success":true,"data":{"id":"work","affects_availability":false}});
    let (c, h) = fake(
        Access::ReadWrite,
        vec![(200, directory.to_string()), (200, updated.to_string())],
    );
    let list = c.calendars().unwrap();
    assert_eq!(list.calendars.len(), 2);
    assert_eq!(list.calendars[0].affects_availability, None);
    let work = &list.calendars[1];
    assert_eq!(work.name, "Business[redacted]");
    assert_eq!(work.role.as_deref(), Some("viewer"));
    assert_eq!(work.color.as_deref(), Some("#3377aa"));
    assert_eq!(work.affects_availability, Some(true));
    c.set_availability(&work.id, false).unwrap();
    let calls = h.join().unwrap();
    assert_eq!(
        calls
            .iter()
            .map(|c| (c.method.as_str(), c.path.as_str()))
            .collect::<Vec<_>>(),
        [
            ("GET", "/api/public/v1/calendars"),
            ("PATCH", "/api/public/v1/calendars/work")
        ]
    );
    assert_eq!(calls[0].body, Value::Null);
    assert_eq!(calls[1].body, json!({"affects_availability":false}));
}

#[test]
fn calendar_preferences_are_account_scoped_with_a_per_key_fallback() {
    let account = |field: &str| {
        let mut body = json!({"success":true,"data":[]});
        body[field] = json!("same-user");
        let legacy = json!({"success":true,"data":[]}).to_string();
        let (c, h) = fake(
            Access::ReadOnly,
            vec![
                (200, body.to_string()),
                (200, legacy.clone()),
                (200, legacy),
            ],
        );
        let id = c.calendars().unwrap().account;
        let fallback = c.calendars().unwrap().account;
        assert_eq!(fallback, c.calendars().unwrap().account);
        assert_eq!(fallback.len(), 64);
        assert!(fallback.bytes().all(|b| b.is_ascii_hexdigit()));
        h.join().unwrap();
        (id, fallback)
    };
    let (first, key1) = account("account_id");
    let (second, key2) = account("user_id");
    assert_eq!(first, second);
    assert_ne!(key1, key2);
}

#[test]
fn directory_rejects_ambiguous_ids() {
    let duplicate = json!({"success":true,"data":[
        {"id":"same","name":"Business"},{"id":"same","name":"Personal"}
    ]});
    let (c, h) = fake(Access::ReadOnly, vec![(200, duplicate.to_string())]);
    assert_eq!(c.calendars().unwrap_err(), Error::BadResponse);
    h.join().unwrap();
}

#[test]
fn scope_denial_stops_calendar_writes() {
    let denied = Err(Error::MissingScope("agent:write"));
    let (c, h) = fake(Access::ReadOnly, vec![]);
    assert_eq!(c.set_availability("personal", true), denied);
    assert!(h.join().unwrap().is_empty());

    let (c, h) = fake(Access::ReadWrite, vec![(403, String::new())]);
    assert_eq!(c.set_availability("personal", true), denied);
    assert_eq!(c.set_availability("personal", true), denied);
    assert_eq!(h.join().unwrap().len(), 1);
}

#[test]
fn availability_rejects_unsafe_ids_and_unconfirmed_changes() {
    let mismatch = json!({"success":true,"data":{"id":"personal","affects_availability":false}});
    let (c, h) = fake(Access::ReadWrite, vec![(200, mismatch.to_string())]);
    for id in ["", "..", "../companion", "a%2Fb", "a?b", "a\\b"] {
        assert_eq!(c.set_availability(id, true), Err(Error::BadResponse));
    }
    assert_eq!(
        c.set_availability("personal", true),
        Err(Error::BadResponse)
    );
    assert_eq!(
        h.join().unwrap()[0].path,
        "/api/public/v1/calendars/personal"
    );
}
