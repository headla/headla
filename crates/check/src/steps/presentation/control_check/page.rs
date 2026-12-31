//! The field of one control in the item form of the control check (issue #270), and what the checks do with it: open a blank form,
//! follow the acts of the script, read what the control shows, leave it, save, and read what the API holds.

use super::judge::{self, Seen};
use super::setup::{key, COLLECTION};
use crate::driver::Admin;
use crate::target::{Request, Target};
use headla::libs::core::presentation::script::{Act, Script, Setup};
use serde_json::Value;

/// What a page needs to read what a control shows: a box gives its value, a switch whether it is on, a group the words of what is
/// checked in it (nothing when nothing is) or the values of its boxes (a day and a time), anything else its words without the grey hint of an empty picker
/// (`.select-placeholder`, `[data-placeholder=true]`).
const SHOWN: &str = "(el => { if (!el) return null; if (el.matches('input, textarea')) return el.value; \
    if (el.hasAttribute('aria-checked')) return el.getAttribute('aria-checked'); \
    if (el.querySelector('[aria-checked]')) return [...el.querySelectorAll('[aria-checked=true]')] \
      .map(e => (e.innerText || e.getAttribute('aria-label') || '').trim()).join(', '); \
    const boxes = [...el.querySelectorAll('input')]; if (el.matches('[role=group]') && boxes.length > 1) return boxes.map(e => e.value).join(' ').trim(); \
    let text = el.matches('[data-placeholder=true]') ? '' : el.innerText || ''; for (const p of el.querySelectorAll('.select-placeholder, [data-placeholder=true]')) text = text.replace(p.innerText, ''); \
    return text.replace(/\\s+/g, ' ').trim(); })";

/// One control, the field it is tried on, and the browser and the API to try it with.
pub struct Field<'a> {
    pub a: &'a Admin,
    pub t: &'a Target,
    pub token: &'a str,
    /// The id of the control.
    pub control: &'static str,
    pub script: Script,
    /// The key of the field.
    pub key: String,
}

impl<'a> Field<'a> {
    pub fn new(a: &'a Admin, t: &'a Target, token: &'a str, control: &'static str, script: Script) -> Field<'a> {
        Field { a, t, token, control, script, key: key(control) }
    }

    /// A selector of the script with the test id of the field in it.
    pub fn sel(&self, s: &str) -> String {
        s.replace("{id}", &format!("field-{}", self.key))
    }

    /// The box around the whole field.
    pub fn wrapper(&self) -> String {
        format!("[data-testid=field-box-{}]", self.key)
    }

    /// Open a blank form of the collection, at the top, with the field there and the page still (a picker whose choices load after
    /// the form is used once they are there).
    pub async fn open_new(&self) -> Result<(), String> {
        self.a.goto(&format!("/admin/content/{COLLECTION}/new")).await?;
        self.a.wait(&self.wrapper()).await?;
        self.a.wait("[data-testid=field-name]").await?;
        self.loaded().await
    }

    /// Open the page of a saved item and wait until its values and the choices of its fields are there and the page is still.
    pub async fn open_item(&self, id: &str) -> Result<(), String> {
        self.a.goto(&format!("/admin/content/{COLLECTION}/{id}")).await?;
        self.a.wait(&self.wrapper()).await?;
        self.a.wait_until("the item to load", "(document.querySelector('[data-testid=field-name]')?.value ?? '') !== ''").await?;
        self.loaded().await
    }

    /// Wait until the form has the choices of its relation fields and is still. Before that a list of choices above the control can grow
    /// and move the control away from under a click (issue #1329).
    pub async fn loaded(&self) -> Result<(), String> {
        self.a.wait_until("the choices of the form", "!!document.querySelector('.item-card[data-loading=false]')").await?;
        self.a.settled().await
    }

    /// Do one thing of the script; with `touch`, a click is a tap.
    pub async fn act(&self, act: &Act, touch: bool) -> Result<(), String> {
        match act {
            Act::Click(s) if touch => self.a.tap(&self.sel(s)).await,
            Act::Click(s) => self.a.click(&self.sel(s)).await,
            Act::Pick(s, words) => {
                let found = format!(
                    "(() => {{ document.querySelectorAll('[data-picked]').forEach(e => e.removeAttribute('data-picked')); \
                     const el = [...document.querySelectorAll({:?})].find(e => e.innerText.trim() === {words:?}); \
                     if (el) el.setAttribute('data-picked', ''); return !!el; }})()",
                    self.sel(s)
                );
                if let Err(e) = self.a.wait_until(&format!("{s} saying {words:?}"), &found).await {
                    let all = format!("[...document.querySelectorAll({:?})].map(e => e.innerText.trim()).join(' / ')", self.sel(s));
                    let there = self.a.eval::<String>(&all).await.unwrap_or_default();
                    return Err(format!("{e}; {s} finds {there:?}; the focus is on {}", self.focus().await));
                }
                if touch {
                    self.a.tap("[data-picked]").await
                } else {
                    self.a.click("[data-picked]").await
                }
            }
            Act::Type(text) => self.a.type_keys(text).await,
            Act::Key(k) => self.a.press(k).await,
        }
    }

    /// Do the acts in turn.
    pub async fn acts(&self, acts: &[Act], touch: bool) -> Result<(), String> {
        for act in acts {
            self.act(act, touch).await?;
        }
        Ok(())
    }

    /// Click the box of the control (for a control with a box) and put the first value in.
    pub async fn put_first(&self) -> Result<(), String> {
        if !self.script.entry.is_empty() {
            self.a.click(&self.sel(self.script.entry)).await?;
        }
        self.acts(self.script.first.acts, false).await?;
        self.leave().await
    }

    /// Leave the control: click the name field (a popover of the control closes).
    pub async fn leave(&self) -> Result<(), String> {
        self.a.click("[data-testid=field-name]").await
    }

    /// Where the keyboard is: the element with the focus by its test id, role, name or class.
    pub async fn focus(&self) -> String {
        let js = "(e => e ? [e.tagName.toLowerCase(), e.dataset.testid, e.getAttribute('role'), e.getAttribute('aria-label'), e.className] \
            .filter(Boolean).join(' ') : 'nothing')(document.activeElement)";
        self.a.eval::<String>(js).await.unwrap_or_else(|e| e)
    }

    /// What the control shows now.
    pub async fn shown(&self) -> Result<String, String> {
        let js = format!("({SHOWN})(document.querySelector({:?})) ?? '(nothing at {})'", self.sel(self.script.shows), self.script.shows);
        self.a.eval(&js).await
    }

    /// Wait until the control shows `want` (a moment for the page to draw); the error says what it shows.
    pub async fn shows(&self, want: &str, when: &str) -> Result<(), String> {
        let mut got = String::new();
        for _ in 0..20 {
            got = self.shown().await?;
            if judge::shown_matches(want, &got) {
                return Ok(());
            }
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        }
        Err(format!("{when}, it shows {got:?}, not {want:?}"))
    }

    /// The text of the box `entry`, whether the field is marked invalid, and the message it shows.
    pub async fn seen(&self, entry: &str) -> Result<Seen, String> {
        let js = format!(
            "(() => {{ const w = document.querySelector({w:?}); const e = document.querySelector({e:?}); \
             const msg = [...w.querySelectorAll('[role=alert], .error-text')].filter(m => m.offsetParent).map(m => m.innerText.trim()).join(' '); \
             return {{ held: e ? (('value' in e && e.matches('input, textarea')) ? e.value : e.innerText) : '', \
             marked: !!w.querySelector('[aria-invalid=true]'), message: msg }}; }})()",
            w = self.wrapper(),
            e = self.sel(entry)
        );
        let v: Value = self.a.eval(&js).await?;
        Ok(Seen {
            held: v["held"].as_str().unwrap_or_default().to_string(),
            marked: v["marked"].as_bool().unwrap_or(false),
            message: v["message"].as_str().unwrap_or_default().to_string(),
        })
    }

    /// Name the item, save the form, and give the id of the item the API then has.
    pub async fn save_new(&self, name: &str) -> Result<String, String> {
        self.a.type_into("[data-testid=field-name]", name).await?;
        self.a.click("[data-testid=save]").await?;
        let list = format!("location.pathname === '/admin/content/{COLLECTION}'");
        self.a.wait_until("the list after saving", &list).await?;
        let path = format!("/items/{COLLECTION}?filter[name][_eq]={name}&fields=id");
        let r = self.t.call(Request::new("GET", &path).token(Some(self.token))).await;
        id_of(&r.data()[0]["id"]).ok_or_else(|| format!("no saved item named {name}: {}", r.text))
    }

    /// Save the form as an item named `name`, read what the API then holds of the field, and take the item away.
    pub async fn saved(&self, name: &str) -> Result<Value, String> {
        let id = self.save_new(name).await?;
        let held = self.stored(&id).await;
        self.remove(&id).await;
        held
    }

    /// A person by the id the field holds: the first and the last name (nothing stays nothing).
    async fn person(&self, id: &Value) -> Result<Value, String> {
        let Some(id) = id.as_str() else {
            return Ok(id.clone());
        };
        let r = self.t.call(Request::new("GET", &format!("/users/{id}")).token(Some(self.token))).await;
        match (r.data()["first_name"].as_str(), r.data()["last_name"].as_str()) {
            (Some(first), Some(last)) => Ok(Value::from(format!("{first} {last}"))),
            _ => Err(format!("the field holds {id:?}, which is no person: {} {}", r.status, r.text)),
        }
    }

    /// The value of the field the API holds for the item (a related row and a person by the name).
    pub async fn stored(&self, id: &str) -> Result<Value, String> {
        let k = &self.key;
        let path = match self.script.setup {
            Setup::Related(_) => format!("/items/{COLLECTION}/{id}?fields={k},{k}.name"),
            Setup::Files => format!("/items/{COLLECTION}/{id}?fields={k},{k}.filename"),
            _ => format!("/items/{COLLECTION}/{id}?fields={k}"),
        };
        let r = self.t.call(Request::new("GET", &path).token(Some(self.token))).await;
        if r.status != 200 {
            return Err(format!("reading item {id} answered {}: {}", r.status, r.text));
        }
        let held = &r.data()[k.as_str()];
        if matches!(self.script.setup, Setup::Person(_)) {
            return self.person(held).await;
        }
        Ok(judge::by_name(held))
    }

    /// Take the item away.
    pub async fn remove(&self, id: &str) {
        let path = format!("/items/{COLLECTION}/{id}");
        self.t.call(Request::new("DELETE", &path).token(Some(self.token))).await;
    }
}

/// The id of an item, as the API gives it (text or a number).
pub fn id_of(v: &Value) -> Option<String> {
    v.as_str().map(str::to_string).or_else(|| v.as_i64().map(|n| n.to_string()))
}
