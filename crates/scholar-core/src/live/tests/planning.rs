use super::*;

#[test]
fn working_hours_overnight_overlap_and_partial_coverage() {
    let now = moment("2026-12-22T22:30:00Z");
    let context = json!({"success":true,"data":{"timezone":"America/New_York","working_hours":{"day_start_hour":17,"day_end_hour":25}}});
    let event = |start: &str, end: &str| json!({"id":"busy","start_time":start,"end_time":end});
    let busy = json!({"success":true,"truncated":true,"connected_partial":true,"data":[
        event("2026-12-23T01:00:00Z","2026-12-23T02:30:00Z"),
        event("2026-12-22T21:00:00Z","2026-12-22T23:00:00Z"),
        event("2026-12-23T01:15:00Z","2026-12-23T01:45:00Z"),
        {"id":"old","status":"canceled","start_time":"2026-12-22T23:00:00Z","end_time":"2026-12-23T01:00:00Z"}
    ]});
    let (c, h) = fake(
        Access::ReadOnly,
        vec![(200, context.to_string()), (200, busy.to_string())],
    );
    let result = c.free_at(120, || now).unwrap();
    assert!(result.truncated && result.connected_partial);
    assert_eq!(result.slots.len(), 8);
    assert_eq!(
        result.slots[0],
        Slot {
            start: moment("2026-12-22T23:00:00Z"),
            end: moment("2026-12-23T01:00:00Z")
        }
    );
    assert_eq!(
        result.slots[1],
        Slot {
            start: moment("2026-12-23T02:30:00Z"),
            end: moment("2026-12-23T06:00:00Z")
        }
    );
    assert!(result.slots.iter().all(|s| s.start >= now));
    let calls = h.join().unwrap();
    assert!(calls[0].path.starts_with("/api/public/v1/context?"));
    assert!(
        calls[1]
            .path
            .starts_with("/api/public/v1/calendar/availability?")
    );
    assert!(calls[1].path.contains("include_connected=true"));
}

#[test]
fn free_refuses_missing_scope_and_invalid_hours() {
    let (c, h) = fake(Access::ReadOnly, vec![(403, String::new())]);
    assert_eq!(c.free(90).unwrap_err(), Error::MissingScope("agent:read"));
    h.join().unwrap();
    let (c,h)=fake(Access::ReadOnly,vec![(200,json!({"success":true,"data":{"working_hours":{"day_start_hour":9,"day_end_hour":8}}}).to_string()),(200,json!({"success":true,"data":[]}).to_string())]);
    assert_eq!(c.free(90).unwrap_err(), Error::BadResponse);
    h.join().unwrap();
}

#[test]
fn note_replay_and_assistant_wire_contract() {
    let note = json!({"success":true,"note":{"id":"one","title":"Lab\nECHO"}}).to_string();
    let proposal =
        json!({"stage":"proposed","assistant_message":"Review\u{1b}","intent":{"action":"update"}})
            .to_string();
    let (c, h) = fake(
        Access::ReadWrite,
        vec![
            (201, note.clone()),
            (200, note),
            (200, proposal),
            (
                200,
                json!({"stage":"confirmed","eventId":"one"}).to_string(),
            ),
        ],
    );
    let note = Action::new("Lab\n*Review*".into());
    assert_eq!(c.note(&note).unwrap().title, "Lab[redacted]");
    c.note(&note).unwrap();
    let plan = Action::new("Schedule lab".into());
    let response = c.ask(&plan).unwrap();
    assert_eq!(response.stage, "proposed");
    assert_eq!(response.assistant_message.as_deref(), Some("Review"));
    assert_eq!(c.ask(&plan).unwrap().event_id.as_deref(), Some("one"));
    let calls = h.join().unwrap();
    assert!(calls.iter().all(|r| r.method == "POST"));
    assert_eq!(calls[0].path, "/api/public/v1/notes");
    assert_eq!(calls[0].body, calls[1].body);
    assert_eq!(calls[0].body["markdown"], "Lab\n*Review*");
    assert_eq!(calls[0].body["title"], "Lab");
    let id = |v: &Value| Uuid::parse_str(v.as_str().unwrap()).unwrap();
    assert_eq!(calls[2].path, "/api/public/v1/assistant/schedule");
    assert_eq!(calls[2].body, calls[3].body);
    assert_eq!(calls[2].body["message"], "Schedule lab");
    assert_eq!(calls[2].body.as_object().unwrap().len(), 2);
    assert_ne!(
        id(&calls[0].body["client_mutation_id"]),
        id(&calls[2].body["idempotency_key"])
    );
}

#[test]
fn writes_refused_locally_and_by_server() {
    let (c, h) = fake(Access::ReadOnly, vec![]);
    let a = Action::new("Lab".into());
    let denied = || Error::MissingScope("agent:write");
    assert_eq!(c.note(&a).unwrap_err(), denied());
    assert_eq!(c.ask(&a).unwrap_err(), denied());
    assert_eq!(c.undo(Uuid::new_v4()).unwrap_err(), denied());
    assert!(h.join().unwrap().is_empty());
    let (c, h) = fake(Access::ReadWrite, vec![(403, String::new())]);
    assert_eq!(c.note(&a).unwrap_err(), denied());
    assert_eq!(c.ask(&a).unwrap_err(), denied());
    assert_eq!(h.join().unwrap().len(), 1);
    let (c, h) = fake(Access::ReadWrite, vec![(401, String::new())]);
    assert_eq!(c.ask(&a).unwrap_err(), Error::WriteDenied);
    assert!(!c.session.is_connected());
    h.join().unwrap();
}

#[test]
fn allowance_is_not_throttling_or_scope_denial() {
    let limit = |code: &str| json!({"code":code,"reset_at":utc(end())}).to_string();
    let (c, h) = fake(
        Access::ReadWrite,
        vec![
            (402, limit("QUOTA_EXCEEDED")),
            (429, limit("USAGE_LIMIT_REACHED")),
            (402, limit("INSUFFICIENT_CREDITS")),
            (403, limit("UPGRADE_REQUIRED")),
            (429, String::new()),
        ],
    );
    let a = Action::new("Lab".into());
    for e in [
        c.ask(&a).unwrap_err(),
        c.note(&a).unwrap_err(),
        c.ask(&a).unwrap_err(),
    ] {
        assert!(
            e.to_string()
                .contains(&end().format("%F %T %:z").to_string())
        );
    }
    assert!(c.ask(&a).unwrap_err().to_string().contains("plan"));
    assert_eq!(c.ask(&a).unwrap_err(), Error::RateLimited);
    h.join().unwrap();
}

#[test]
fn workflow_and_undo_receipts() {
    let id = Uuid::new_v4();
    let (c,h)=fake(Access::ReadWrite,vec![
        (200,json!({"stage":"workflow","status":"running","workflow_id":id}).to_string()),
        (207,json!({"success":false,"workflow_id":id,"canceled_event_ids":["a"],"receipts":[{"event_id":"b","http_status":500}]}).to_string()),
        (200,json!({"success":true,"workflow_id":id,"canceled_event_ids":["a","b"]}).to_string()),
        (410,String::new())]);
    let plan = c.ask(&Action::new("Lab".into())).unwrap();
    assert_eq!(plan.status.as_deref(), Some("running"));
    assert_eq!(plan.workflow_id, Some(id));
    assert_eq!(
        c.undo(id).unwrap_err(),
        Error::PartialUndo(vec!["a".into()], vec!["b".into()])
    );
    assert_eq!(c.undo(id).unwrap().canceled_event_ids, ["a", "b"]);
    assert!(c.undo(id).unwrap_err().to_string().contains("seven-day"));
    let calls = h.join().unwrap();
    assert_eq!(
        calls[1].path,
        format!("/api/public/v1/assistant/workflows/{id}/undo")
    );
    assert_eq!(calls[1].body, Value::Null);
}

#[test]
fn detailed_conflict_preserves_replay_identity() {
    let conflict=json!({"stage":"conflict","conflicts":[{"id":"1","title":"Lab\u{1b}","start_time":"2026-12-23T17:00:00Z","end_time":"2026-12-23T18:00:00Z"}]}).to_string();
    let (c, h) = fake(
        Access::ReadWrite,
        vec![(409, conflict.clone()), (409, conflict)],
    );
    let a = Action::new("Book lunch".into());
    assert!(matches!(c.ask_detailed(&a),Err(Error::Conflict(rows)) if rows[0].title=="Lab"));
    assert!(matches!(c.ask(&a), Err(Error::Action(_))));
    let calls = h.join().unwrap();
    assert_eq!(calls[0].body, calls[1].body);
}
