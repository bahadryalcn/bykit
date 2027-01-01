//! `--real-click` and `--hover`: real mouse input on one element.

use super::*;

/// `(selector, click, at)`: `there` if the mouse, which is at the point `at`, reaches
/// the element. Otherwise, or if `at` is null, where it can reach the element, with as
/// little scrolling as possible, or what is in the way. A click on a label goes to its
/// control, so for a click either may be on top of the other, unless the click would go
/// to a link or another control inside the label. These are what HTML calls interactive
/// content. A click that would open a native list or a file dialog is refused, also on
/// a label: these are not part of the page, and can block it.
const REACH: &str = r#"
const e=selector===null?this:query(document,selector);
if(!e)return{state:'missing'};
const control=e instanceof HTMLLabelElement?e.control:null;
if([e,closest(e,'button'),control].some(n=>n&&matches(n,':disabled')))return{state:'disabled'};
const rects=[...rectsOf(e)];
if(!rects.length||getComputedStyle(e).visibility!=='visible')return{state:'hidden'};
if(!rects.some(r=>r.width>=1&&r.height>=1))return{state:'empty'};
const interactive='a[href],audio[controls],button,details,embed,iframe,img[usemap],input,label,select,textarea,video[controls]';
const slotOf=get('Element','assignedSlot');
const target=n=>{
 while(n&&n!==control&&!(n instanceof Element&&matches(n,interactive)))n=(n instanceof Element?slotOf(n):null)??up(n);
 return n};
const reaches=hit=>{
 if(click&&e instanceof HTMLLabelElement)return!!hit&&[e,control].includes(target(hit)??0);
 if(within(hit,e))return true;
 const to=click&&target(hit);
 return to instanceof HTMLLabelElement&&to.control===e};
const checked=(hit,seen)=>{
 let n=click?target(hit):null;
 if(n instanceof HTMLLabelElement)n=n.control;
 if(!n||matches(n,':disabled'))return seen;
 if(n instanceof HTMLSelectElement&&!n.multiple&&n.size<=1&&getComputedStyle(n).appearance!=='base-select')return{state:'native-list'};
 if(n instanceof HTMLInputElement&&n.type==='file')return{state:'file-input'};
 return seen};
if(at){
 const hit=hitAt(at);
 if(reaches(hit))return checked(hit,{state:'ok',there:true})}
let cover;
for(const block of['nearest','center','start','end']){
 reveal(e,{block,inline:block,behavior:'instant'});
 for(const clip of[false,true]){
  const point=middle(e,clip);
  if(!point)break;
  const hit=hitAt(point);
  if(reaches(hit)){
   const{x,y,width,height}=boxOf(e);
   return checked(hit,{state:'ok',point,box:[x,y,width,height]})}
  cover=hit}}
if(cover===undefined)return{state:'outside'};
if(!cover)return{state:'covered',by:'something'};
const id=call('Element','getAttribute')(cover,'id'),name=get('Element','classList')(cover)[0];
return{state:'covered',by:get('Element','localName')(cover)+(id?'#'+id:name?'.'+name:'')}"#;

pub fn click(tab: &mut Tab, selector: &str) -> Result<()> {
    let flag = "--real-click";
    let point = match viewport_point(selector) {
        Some(point) => move_to(tab, flag, selector, point)?,
        None => reach(tab, flag, selector, true, None)?,
    };
    let pressed = mouse(tab, "mousePressed", point, 1);
    if !tab.call_sent() {
        // Then there is nothing to release.
        let when = " before the click was sent";
        return pressed.map_err(|e| step_failed(tab, flag, selector, when, e));
    }
    let dialog = dialog_at_reply(tab, &pressed);
    // The page can ignore input while a dialog is open, for example one that the press
    // opened. So the release waits for the reply to the press and for open dialogs. It
    // is sent in any case, but never twice: if the first one did arrive after all, a
    // second one could be another click.
    let closed = tab.with_grace(RELEASE_GRACE, Tab::catch_up);
    let released = tab.with_grace(RELEASE_GRACE, |tab| {
        let event = mouse_event("mouseReleased", point, 0);
        tab.release("Input.dispatchMouseEvent", event)
    });
    let held = dialog_at_reply(tab, &released);
    let when = " after its input was sent, which can still take effect";
    match pressed.and(closed).and(released) {
        Err(e) => Err(step_failed(tab, flag, selector, when, e)),
        Ok(_) => check_taken(flag, selector, dialog, held, "mouse button"),
    }
}

/// `X,Y` in CSS pixels. No CSS selector starts with a digit, so this is never one.
fn viewport_point(target: &str) -> Option<Point> {
    let (x, y) = target.split_once(',')?;
    let axis = |text: &str| text.trim().parse::<u16>().ok().map(f64::from);
    Some([axis(x)?, axis(y)?])
}

/// Move the mouse to a point of the viewport, whatever is there.
fn move_to(tab: &mut Tab, flag: &str, target: &str, point: Point) -> Result<Point> {
    let before = " before the click was sent";
    tab.call("Page.bringToFront", json!({}))
        .map_err(|e| step_failed(tab, flag, target, before, e))?;
    if tab.dialog().is_some() {
        let _ = tab.settle_dialogs();
    }
    let inside = format!("{}<innerWidth&&{}<innerHeight", point[0], point[1]);
    if World::new().eval(tab, &inside)? != Value::Bool(true) {
        return Err(input(format!(
            "{flag} {target}: the point is outside the viewport"
        )));
    }
    mouse(tab, "mouseMoved", point, 0).map_err(|e| step_failed(tab, flag, target, before, e))?;
    // Let handlers of the move run before the press, as for an element.
    tab.pause(50)?;
    Ok(point)
}

pub fn hover(tab: &mut Tab, selector: &str) -> Result<()> {
    reach(tab, "--hover", selector, false, None)?;
    Ok(())
}

pub(super) fn hover_ref(tab: &mut Tab, reference: &str, element: refs::Element) -> Result<()> {
    reach(tab, "--hover-ref", reference, false, Some(element))?;
    Ok(())
}

/// Move the mouse to the element and return where it is. For a click, handlers of the
/// move can cover or move the element, so this checks again that the mouse reaches it.
/// If it does not, the mouse follows the element until the deadline.
fn reach(
    tab: &mut Tab,
    flag: &str,
    selector: &str,
    click: bool,
    element: Option<refs::Element>,
) -> Result<Point> {
    // A hidden tab gets no input; a popup from an earlier action would hide this one.
    if let Err(e) = tab.call("Page.bringToFront", json!({})) {
        let when = if click {
            " before the click was sent"
        } else {
            " before its input was sent"
        };
        return Err(step_failed(tab, flag, selector, when, e));
    }
    // With an object id, REACH runs on the same element for both hit tests.
    let quoted = serde_json::to_string(&element.is_none().then_some(selector))?;
    let mut world = World::new();
    world.element = element;
    let mut at: Option<Point> = None;
    loop {
        let script = format!(
            "((selector,click,at)=>{{{HIT}{REACH}}})({quoted},{click},{})",
            json!(at)
        );
        // Twice the same: the element does not move.
        let seen = poll(
            tab,
            &mut world,
            flag,
            selector,
            &script,
            |previous, seen| seen["there"] == true || previous == seen,
        )?;
        if tab.dialog().is_some() {
            // The page would ignore the input. Wait, then check again.
            let _ = tab.settle_dialogs();
            continue;
        }
        if let Some(point) = at.filter(|_| seen["there"] == true) {
            return Ok(point);
        }
        let point = [0usize, 1].map(|axis| seen["point"][axis].as_f64().unwrap_or(0.0));
        let moved = mouse(tab, "mouseMoved", point, 0);
        let dialog = dialog_at_reply(tab, &moved);
        if let Err(e) = moved {
            let when = match (click, tab.call_sent()) {
                (true, _) => " before the click was sent",
                (false, true) => " after its input was sent, which can still take effect",
                (false, false) => " before its input was sent",
            };
            return Err(step_failed(tab, flag, selector, when, e));
        }
        if !click {
            check_taken(flag, selector, dialog, None, "")?;
            return Ok(point);
        }
        // Let handlers and the re-render they start run before the next check.
        tab.pause(50)?;
        // A move that the page may have ignored is made again: nothing is pressed yet.
        at = dialog.is_none().then_some(point);
    }
}
