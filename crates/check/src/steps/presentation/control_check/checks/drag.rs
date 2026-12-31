//! Drag, for a control whose script says it is a scale with a thumb (`range`): a drag that starts on the thumb and one that starts on the track, away
//! from the thumb, both move the value to where the pointer is let go (within a tenth of the scale). Such a control that draws no
//! slider fails, and so does one that draws a slider and does not say so; the others leave the check out.

use super::{Check, Field, Outcome};
use crate::driver::pointer::{Phase, Pointer};
use crate::driver::Admin;
use headla::libs::core::presentation::script::Script;
use headla::libs::core::registry::Entry;
use serde::Deserialize;

pub struct Drag;

pub static ENTRY: Drag = Drag;

impl Entry for Drag {
    fn id(&self) -> &'static str {
        "drag"
    }

    fn order(&self) -> u16 {
        70
    }
}

/// The track (the box around the thumb: left, width, middle), the thumb's middle and the scale.
#[derive(Deserialize, Debug)]
pub struct Range {
    pub x: f64,
    pub w: f64,
    pub y: f64,
    pub thumb: f64,
    pub min: f64,
    pub max: f64,
}

/// The first slider in the field, scrolled into the middle of the window; None when there is none.
pub async fn range(a: &Admin, wrapper: &str) -> Result<Option<Range>, String> {
    let js = format!(
        "JSON.stringify((() => {{ const s = document.querySelector({wrapper:?} + ' [role=slider]'); if (!s || !s.offsetParent) return null; \
         s.scrollIntoView({{ block: 'center', behavior: 'instant' }}); const t = s.parentElement.getBoundingClientRect(), r = s.getBoundingClientRect(); \
         return {{ x: t.x, w: t.width, y: r.y + r.height / 2, thumb: r.x + r.width / 2, \
         min: +(s.getAttribute('aria-valuemin') || 0), max: +(s.getAttribute('aria-valuemax') || 100) }}; }})())"
    );
    let text: String = a.eval(&js).await?;
    serde_json::from_str(&text).map_err(|e| format!("the slider: {e}"))
}

/// Where the slider of the control is when its script says it is a scale, None when it says it is not; what the page draws has to agree.
pub async fn declared(f: &Field<'_>) -> Result<Option<Range>, String> {
    match (f.script.range, range(f.a, &f.wrapper()).await?) {
        (true, None) => Err("its script says it is a scale, but it draws no slider to drag".into()),
        (false, Some(_)) => Err("it draws a slider, but its script does not say it is a scale (`range`)".into()),
        (_, found) => Ok(found),
    }
}

/// The value the slider says.
pub async fn value(a: &Admin, wrapper: &str) -> Result<f64, String> {
    let js = format!("+document.querySelector({wrapper:?} + ' [role=slider]').getAttribute('aria-valuenow')");
    a.eval(&js).await
}

/// Press at `from`, move in steps to the fraction `to` of the track, let go; the value is then near that fraction of the scale.
pub async fn stroke(a: &Admin, wrapper: &str, by: Pointer, from: (f64, f64), to: f64) -> Result<f64, String> {
    let r = range(a, wrapper).await?.ok_or("the slider went away")?;
    let end = r.x + to * r.w;
    a.pointer(by, Phase::Down, from).await?;
    for k in 1..=10 {
        let x = from.0 + (end - from.0) * f64::from(k) / 10.0;
        a.pointer(by, Phase::Move, (x, r.y)).await?;
    }
    a.pointer(by, Phase::Up, (end, r.y)).await?;
    a.frames(2).await?;
    let got = value(a, wrapper).await?;
    let want = r.min + to * (r.max - r.min);
    if (got - want).abs() > (r.max - r.min) / 10.0 {
        return Err(format!("let go at {:.0} % of the track, the value is {got}, not near {want}", to * 100.0));
    }
    Ok(got)
}

impl Check for Drag {
    fn not_for(&self, s: &Script) -> Option<&'static str> {
        (!s.range).then_some("not a scale: there is no thumb to drag")
    }

    fn run<'a>(&'a self, f: &'a Field<'a>) -> Outcome<'a> {
        Box::pin(async move {
            let w = f.wrapper();
            let r = declared(f).await?.ok_or("its script does not say it is a scale")?;
            let thumb = stroke(f.a, &w, Pointer::Mouse, (r.thumb, r.y), 0.8).await.map_err(|e| format!("from the thumb: {e}"))?;
            let r = range(f.a, &w).await?.ok_or("the slider went away")?;
            let off = (r.x + 0.15 * r.w, r.y);
            let track = stroke(f.a, &w, Pointer::Mouse, off, 0.3).await.map_err(|e| format!("from the track: {e}"))?;
            Ok(format!("a drag from the thumb gave {thumb}, one from the track gave {track}"))
        })
    }
}
