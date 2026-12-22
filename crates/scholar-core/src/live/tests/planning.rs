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
