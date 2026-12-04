//! `--drag FROM TO`: a drag with real input events, as a pointer drag or, when the page
//! starts a native one, as HTML5 drag and drop.

use super::*;

/// How long Chrome may take to report a native drag that the page started.
const INTERCEPT: Duration = Duration::from_secs(2);
/// Time for cleanup, also after the deadline.
const GRACE: Duration = Duration::from_secs(2);
const STEPS: u32 = 10;

/// `look(element)`: `{point}` in the middle of its visible part, `{far}` when none of it
/// is in view, or `{covered}` when something else is on top there.
const LOOK: &str = r#"
const look=e=>{
 const onTop=hit=>within(hit,e)||!!hit&&getComputedStyle(e).pointerEvents==='none'&&call('Node','contains')(hit,e);
 for(const clip of[false,true]){
  const point=middle(e,clip);
  if(!point)return{far:true};
  if(onTop(hitAt(point)))return{point}}
 return{covered:true}};"#;

/// Both elements' points with as little scrolling as possible, or what is wrong (`0` is
/// FROM, `1` is TO).
const LOCATE: &str = r#"
const find=s=>{try{return query(document,s)}catch{return false}};
const all=[find(from),find(to)];
for(const i of[0,1])if(all[i]===false)return{invalid:i};
for(const i of[0,1])if(!all[i])return{missing:i};
for(const i of[0,1])if(![...rectsOf(all[i])].some(r=>r.width>=1&&r.height>=1))return{empty:i};
let problem={far:true};
for(const block of['nearest','center','start','end'])for(const[first,second]of[[0,1],[1,0]]){
 reveal(all[first],{block,inline:block,behavior:'instant'});
 reveal(all[second],{block:'nearest',inline:'nearest',behavior:'instant'});
 const seen=all.map(look);
 if(seen.every(s=>s.point))return{points:seen.map(s=>s.point)};
 if(!seen.some(s=>s.far))problem={covered:seen.findIndex(s=>s.covered)}}
return problem"#;

/// What has to be undone when the drag ends early.
#[derive(Default)]
struct Held {
    intercepting: bool,
    pressed: bool,
    /// The release was sent, at least in part, even if it was never answered.
    released: bool,
    at: Point,
    /// The payload of a native drag that was not dropped yet.
    data: Option<Value>,
}

pub fn run(tab: &mut Tab, from: &str, to: &str, size: (u32, u32)) -> Result<()> {
    let label = format!("--drag {from} {to}");
    let mut held = Held::default();
    let result = tab.stop_on_dialog(|tab| {
        let points = locate(tab, [from, to], &label, size)?;
        perform(tab, to, points, &mut held)
    });
    // Also when the drag went through: with a dialog open the page ignored the input.
    let dialog = tab.dialog();
    let released = tab.with_grace(GRACE, |tab| release(tab, &mut held));
    if let Some(kind) = dialog {
        let outcome = match (tab.dialog(), tab.accepts_dialogs()) {
            (None, false) => "it was dismissed and the mouse released",
            (None, true) => "it was accepted and the mouse released",
            (Some(_), _) => "it could not be closed",
        };
        return Err(because(
            "refused",
            failed(format!(
                "{label}: the page opened a dialog ({kind}); {outcome}"
            )),
        ));
    }
    match result.and(released) {
        Err(e) if e.reason.is_some() => Err(e),
        Err(_) if Instant::now() >= tab.deadline => Err(because(
            "timeout",
            failed(format!(
                "{label}: timed out after {}s during the drag (raise --timeout)",
                tab.timeout.as_secs()
            )),
        )),
        Err(e) => Err(because(
            "browser",
            failed(format!("{label}: {}", e.message)),
        )),
        Ok(()) => Ok(()),
    }
}

/// Wait until both elements exist and can be reached together.
fn locate(
    tab: &mut Tab,
    selectors: [&str; 2],
    label: &str,
    (width, height): (u32, u32),
) -> Result<[Point; 2]> {
    let quoted = [
        serde_json::to_string(selectors[0])?,
        serde_json::to_string(selectors[1])?,
    ];
    let script = format!(
        "((from,to)=>{{{HIT}{LOOK}{LOCATE}}})({},{})",
        quoted[0], quoted[1]
    );
    let name = |index: &Value| selectors[usize::from(index == 1)];
    // What the last check that was answered found.
    let mut last = None;
    let mut found_at = None;
    loop {
        let seen = match tab.eval(script.clone()) {
            Ok(seen) => seen,
            Err(e) if e.reason.is_some() => return Err(e),
            // The script ran, so this is an answer, also after the deadline.
            Err(e) if e.message.starts_with("page script failed: ") => return Err(e),
            // As for `--click`: the deadline can pass before this check is sent or
            // answered. What an earlier one found still counts.
            Err(_) if Instant::now() >= tab.deadline => match last.take() {
                Some(seen) => seen,
                None => {
                    let both = selectors.join(" ");
                    return Err(if tab.call_sent() {
                        no_answer(tab, "--drag", &both, "")
                    } else {
                        too_late(tab, "--drag", &both, " before the drag was sent")
                    });
                }
            },
            Err(e) => return Err(e),
        };
        if let Some(index) = seen.get("invalid") {
            let quoted = &quoted[usize::from(index == 1)];
            return Err(because(
                "path_syntax",
                input(format!("invalid --drag {quoted}")),
            ));
        }
        if let Some(index) = seen.get("missing") {
            if Instant::now() >= tab.deadline {
                return Err(because(
                    "not_found",
                    failed(format!(
                        "{label}: no element matched {} within {}s",
                        name(index),
                        tab.timeout.as_secs()
                    )),
                ));
            }
            found_at = None;
        } else {
            if let Some(points) = seen.get("points") {
                let at = |i: usize, axis: usize| points[i][axis].as_f64().unwrap_or(0.0);
                return Ok([[at(0, 0), at(0, 1)], [at(1, 0), at(1, 1)]]);
            }
            let since = *found_at.get_or_insert_with(Instant::now);
            if since.elapsed() >= SETTLE || Instant::now() >= tab.deadline {
                let (reason, problem) = if let Some(index) = seen.get("empty") {
                    let name = name(index);
                    (
                        "not_found",
                        format!("{name} matched an element with no size"),
                    )
                } else if let Some(index) = seen.get("covered") {
                    ("refused", format!("another element covers {}", name(index)))
                } else {
                    let problem = format!(
                        "both elements cannot be in the {width}×{height} viewport at once (try a larger --size)"
                    );
                    ("refused", problem)
                };
                return Err(because(reason, failed(format!("{label}: {problem}"))));
            }
        }
        last = Some(seen);
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn perform(tab: &mut Tab, to: &str, [start, end]: [Point; 2], held: &mut Held) -> Result<()> {
    // A hidden tab gets no input; a popup from an earlier action would hide this one.
    tab.call("Page.bringToFront", json!({}))?;
    // The listener lives in its own world, out of reach of the page's scripts.
    let frame = tab.call("Page.getFrameTree", json!({}))?["frameTree"]["frame"]["id"].clone();
    let world = tab.call("Page.createIsolatedWorld", json!({"frameId": frame}))?
        ["executionContextId"]
        .clone();
    eval_in(
        tab,
        &world,
        "globalThis.started=false;addEventListener('dragstart',e=>setTimeout(()=>{\
         if(!e.defaultPrevented)started=true}),true)",
    )?;
    held.intercepting = true;
    tab.call("Input.setInterceptDrags", json!({"enabled": true}))?;
    held.at = start;
    mouse(tab, "mouseMoved", start, 0)?;
    // Nothing is pressed yet, so these are from an earlier drag. Its last input came
    // before this move, which the page has answered, so no more of them can follow.
    tab.drop_events("Input.dragIntercepted");
    let pressed = mouse(tab, "mousePressed", start, 1);
    // Not if the deadline has just passed: a release without a press could be a click.
    held.pressed = tab.call_sent();
    pressed?;
    // Small moves first: drags start only after a few pixels.
    let (dx, dy) = (end[0] - start[0], end[1] - start[1]);
    let length = dx.hypot(dy);
    let (dx, dy) = match length {
        length if length >= 15.0 => (dx / length, dy / length),
        _ if start[0] >= 15.0 => (-1.0, 0.0),
        _ => (1.0, 0.0),
    };
    for distance in [2.0, 7.0, 15.0] {
        step(
            tab,
            held,
            [start[0] + dx * distance, start[1] + dy * distance],
        )?;
    }
    held.data = native(tab, &world)?;
    if held.data.is_none() {
        // In case a page handler kept the event from the listener.
        held.data = intercepted(tab, Duration::from_millis(50))?;
    }
    // Pages often move things when a drag starts.
    let target = serde_json::to_string(to)?;
    let moved = format!(
        "(to=>{{{HIT}{LOOK}const e=query(document,to);return e?look(e).point:null}})({target})"
    );
    let moved = eval_in(tab, &world, &moved)?;
    let end = match (moved[0].as_f64(), moved[1].as_f64()) {
        (Some(x), Some(y)) => [x, y],
        _ => end,
    };
    let from = held.at;
    for index in 1..=STEPS {
        if held.data.is_some() {
            break;
        }
        let part = f64::from(index) / f64::from(STEPS);
        let point = [0, 1].map(|axis| from[axis] + (end[axis] - from[axis]) * part);
        step(tab, held, point)?;
        held.data = intercepted(tab, Duration::ZERO)?;
    }
    if held.data.is_none() {
        held.data = native(tab, &world)?;
    }
    if let Some(data) = held.data.clone() {
        held.at = end;
        for kind in ["dragEnter", "dragOver", "dragOver", "drop"] {
            drag_event(tab, kind, end, &data)?;
            if kind != "drop" {
                tab.pause(16)?;
            }
        }
        held.data = None;
    }
    // With a dialog open, the page would ignore the release, so cleanup closes the
    // dialog and sends it then. So let the page handle the earlier input first, which
    // can also replace the page and end this world. The browser process answers the
    // second call, which fails if a dialog is open.
    let _ = eval_in(tab, &world, "new Promise(r=>setTimeout(r))");
    tab.call("Page.getNavigationHistory", json!({}))?;
    // After a native drop too: the page must never be left with the button down.
    let released = mouse(tab, "mouseReleased", held.at, 0);
    // Never sent twice: if the first one did arrive, another could be a second click.
    held.released = tab.call_sent();
    released?;
    held.pressed = false;
    // Let handlers and the re-render they start run before the next step.
    tab.pause(50)
}

/// The payload of a native drag if the page has started one.
fn native(tab: &mut Tab, world: &Value) -> Result<Option<Value>> {
    let started = eval_in(tab, world, "new Promise(r=>setTimeout(()=>r(started)))")?;
    let wait = if started == json!(true) {
        INTERCEPT
    } else {
        Duration::ZERO
    };
    intercepted(tab, wait)
}

fn intercepted(tab: &mut Tab, wait: Duration) -> Result<Option<Value>> {
    let event = tab.take_event("Input.dragIntercepted", wait)?;
    Ok(event.map(|event| event["params"]["data"].clone()))
}

fn eval_in(tab: &mut Tab, world: &Value, expression: &str) -> Result<Value> {
    let result = tab.call(
        "Runtime.evaluate",
        json!({"expression": expression, "contextId": world, "returnByValue": true,
            "awaitPromise": true}),
    )?;
    Ok(result["result"]["value"].clone())
}

fn step(tab: &mut Tab, held: &mut Held, point: Point) -> Result<()> {
    held.at = point;
    mouse(tab, "mouseMoved", point, 1)?;
    tab.pause(16)
}

fn drag_event(tab: &mut Tab, kind: &str, [x, y]: Point, data: &Value) -> Result<()> {
    tab.call(
        "Input.dispatchDragEvent",
        json!({"type": kind, "x": x, "y": y, "data": data}),
    )?;
    Ok(())
}

/// Undo what is still held: cancel a native drag, release the mouse and turn
/// interception off. Each call is sent even if an earlier one failed or got no reply.
fn release(tab: &mut Tab, held: &mut Held) -> Result<()> {
    // First, because an open dialog makes the page drop the release. It would also
    // block every later call: a new connection cannot close it.
    let _ = tab.settle_dialogs();
    let mut result = Ok(());
    // A native drag can have started even if its payload was never read: a dialog or a
    // slow handler got in the way. Unless it is cancelled, the tab ignores all later
    // keys and drags. Without a native drag the cancel does nothing.
    let unread = || json!({"items": [], "dragOperationsMask": 1});
    let data = held.data.take().or_else(|| held.pressed.then(unread));
    if let Some(data) = data {
        result = result.and(drag_event(tab, "dragCancel", held.at, &data));
    }
    if held.pressed && !held.released {
        let event = mouse_event("mouseReleased", held.at, 0);
        let released = tab.release("Input.dispatchMouseEvent", event);
        result = result.and(released.map(|_| ()));
    }
    if held.intercepting {
        let off = tab.call("Input.setInterceptDrags", json!({"enabled": false}));
        result = result.and(off.map(|_| ()));
    }
    // Closing one dialog can let a script open the next.
    let _ = tab.settle_dialogs();
    if tab.dialog().is_none() {
        // The release, if it had to wait. It can be a click that opens a dialog.
        result = result.and(tab.send_held());
        let _ = tab.settle_dialogs();
    }
    result
}
