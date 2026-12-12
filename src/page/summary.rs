//! Bounded summary of visible page landmarks and controls, without field values.
use super::{a11y, flat, flow, network, Tab, World};
use crate::{failed, Result};
use serde::Deserialize;
use std::collections::HashSet;

const TEXT_CHARS: usize = 100;

const SURVEY: &str = r#"(passwords => {
  const fields = 'input:not([type=hidden],[type=submit],[type=button],[type=reset],[type=image]),textarea,select,[role=textbox],[role=combobox],[role=searchbox],[role=checkbox],[role=radio],[contenteditable]:not([contenteditable=false i])';
  const actions = 'button,input[type=submit],input[type=button],input[type=reset],input[type=image],[role=button],a[href],[role=link]';
  const hidden = '[hidden],[inert],[aria-hidden=true i]';
  const compact = raw => raw && raw.length <= 4096 ? raw.trim().replace(/\s+/g, ' ') : '';
  const visible = e => e.getClientRects().length > 0 && !e.closest(hidden) &&
    getComputedStyle(e).visibility === 'visible' && getComputedStyle(e).opacity !== '0';
  const text = root => {
    if (!root || root.matches(fields)) return '';
    const walker = document.createTreeWalker(root, NodeFilter.SHOW_ELEMENT | NodeFilter.SHOW_TEXT, {
      acceptNode: n => n.nodeType === Node.TEXT_NODE ? NodeFilter.FILTER_ACCEPT :
        n.matches(fields + ',' + hidden + ',script,style,template') || getComputedStyle(n).display === 'none'
          || getComputedStyle(n).visibility !== 'visible' ? NodeFilter.FILTER_REJECT : NodeFilter.FILTER_SKIP
    });
    let out = '', visited = 0;
    for (let n; (n = walker.nextNode()); ) {
      if (++visited > 512 || out.length + n.data.length > 4096) return '';
      out += n.data;
    }
    return compact(out);
  };
  const linked = (e, attr) => compact((e.getAttribute(attr) ?? '').trim().split(/\s+/, 8)
    .map(id => text(document.getElementById(id))).filter(Boolean).join(' '));
  const labelled = e => linked(e, 'aria-labelledby') || compact(e.getAttribute('aria-label'));
  const disabled = e => e.matches(':disabled') || !!e.closest('[aria-disabled=true i]');
  const fieldName = e => labelled(e) || compact(Array.from(e.labels ?? []).map(text).join(' ')) ||
    compact(e.getAttribute('placeholder')) || compact(e.getAttribute('name')) ||
    (e.matches('input[type=password i]') ? 'Password' : e.matches('select') ? 'Select' : 'Input');
  const actionName = e => labelled(e) || text(e) || compact(e.getAttribute('alt')) ||
    (e.matches('input[type=submit i],input[type=button i],input[type=reset i]') && compact(e.getAttribute('value'))) ||
    (e.matches('input[type=submit i]') ? 'Submit' : e.matches('input[type=reset i]') ? 'Reset' : '');
  const available = (elements, cap, describe) => {
    const rows = [], seen = new Set();
    let scanned = 0;
    for (const element of elements) {
      if (++scanned > 1024) break;
      if (!visible(element)) continue;
      const row = describe(element);
      if (!row.label || seen.has(row.label)) continue;
      rows.push(row);
      seen.add(row.label);
      if (rows.length === cap) break;
    }
    return rows;
  };
  const main = Array.from(document.querySelectorAll('main,[role=main]')).find(visible);
  const form = Array.from((main ?? document).querySelectorAll('form,[role=form]')).find(visible);
  function* candidates(selector) {
    if (form) yield* form.querySelectorAll(selector);
    if (main) yield* main.querySelectorAll(selector);
    yield* document.querySelectorAll(selector);
  }
  const headingIn = root => available(root.querySelectorAll('h1,h2,[role=heading]'), 1,
    e => ({label: labelled(e) || text(e)}))[0]?.label;
  const heading = (main && headingIn(main)) || headingIn(document) ||
    (form && labelled(form)) || (main && labelled(main)) || '';
  const errors = available(document.querySelectorAll('[role=alert],[aria-live=assertive i],[aria-invalid=true i]'), 4,
    e => ({label: e.matches('[aria-invalid=true i]')
      ? linked(e, 'aria-errormessage') || linked(e, 'aria-describedby') || fieldName(e) + ' is invalid'
      : labelled(e) || text(e)}));
  const formFields = available(candidates(fields), 8,
    e => ({label: fieldName(e), required: e.matches(':required,[aria-required=true i]'), disabled: disabled(e)}));
  const important = available(candidates(actions), 6,
    e => ({label: actionName(e), disabled: disabled(e)}));
  return {state: passwords.state, values: passwords.values, title: document.title,
    url: location.href, heading, fields: formFields, errors, actions: important};
})"#;

#[derive(Deserialize)]
struct Item {
    label: String,
    #[serde(default)]
    required: bool,
    #[serde(default)]
    disabled: bool,
}

#[derive(Deserialize)]
struct Page {
    title: String,
    url: String,
    heading: String,
    fields: Vec<Item>,
    errors: Vec<Item>,
    actions: Vec<Item>,
}

pub(super) struct Summary {
    page: Page,
    secrets: a11y::Secrets,
}

pub(super) fn collect(tab: &mut Tab) -> Result<Summary> {
    let script = format!("{SURVEY}({}(true))", a11y::PLAIN_VALUES);
    let mut seen = World::new().eval(tab, &script)?;
    if seen["state"] != "found" {
        return Err(failed("--summary: the page changed during inspection"));
    }
    let secrets = a11y::Secrets::new(serde_json::from_value(seen["values"].take())?);
    let page = serde_json::from_value(seen)?;
    Ok(Summary { page, secrets })
}

impl Summary {
    fn safe(&self, text: &str, redactor: Option<&flow::Redactor>) -> String {
        flow::redact_field(redactor, &network::redact_text(&self.secrets.full(text)))
    }

    pub(super) fn header(&self, redactor: Option<&flow::Redactor>) -> (String, String) {
        let url = self.secrets.full(&network::redact_url(&self.page.url));
        (
            self.safe(&self.page.title, redactor),
            flow::redact_field(redactor, &url),
        )
    }

    pub(super) fn lines(&self, title: &str, redactor: Option<&flow::Redactor>) -> Vec<String> {
        let mut lines = Vec::new();
        let heading = flat(&self.safe(&self.page.heading, redactor), TEXT_CHARS);
        if !heading.is_empty() && !heading.eq_ignore_ascii_case(title) {
            lines.push(format!("Heading: {heading}"));
        }
        for (label, items, limit) in [
            ("Fields", &self.page.fields, 8),
            ("Errors", &self.page.errors, 4),
            ("Actions", &self.page.actions, 6),
        ] {
            let mut seen = HashSet::new();
            let rows: Vec<_> = items
                .iter()
                .take(limit)
                .filter_map(|item| {
                    let name = flat(&self.safe(&item.label, redactor), TEXT_CHARS);
                    if name.is_empty() || !seen.insert(name.to_lowercase()) {
                        return None;
                    }
                    let required = if item.required { " (required)" } else { "" };
                    let disabled = if item.disabled { " (disabled)" } else { "" };
                    Some(format!("{name}{required}{disabled}"))
                })
                .collect();
            if !rows.is_empty() {
                lines.push(format!("{label}: {}", rows.join(" · ")));
            }
        }
        lines
    }
}
