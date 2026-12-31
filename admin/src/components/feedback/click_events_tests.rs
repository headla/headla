//! What a unit test of a component needs to click in it: the admin has no event converter outside the browser, so a test installs
//! [`Clicks`], which turns every event it sends into a plain left click. Helpers find the elements that answer a click and press one, or
//! read what a component draws.

use dioxus::core::{AttributeValue, ElementId, Event, Mutation, Mutations};
use dioxus::html::geometry::{ClientPoint, ElementPoint, PagePoint, ScreenPoint};
use dioxus::html::input_data::{MouseButton, MouseButtonSet};
use dioxus::prelude::*;
use std::rc::Rc;

/// A plain left click at the corner of the page.
struct Click;

impl InteractionLocation for Click {
    fn client_coordinates(&self) -> ClientPoint {
        ClientPoint::new(0.0, 0.0)
    }
    fn screen_coordinates(&self) -> ScreenPoint {
        ScreenPoint::new(0.0, 0.0)
    }
    fn page_coordinates(&self) -> PagePoint {
        PagePoint::new(0.0, 0.0)
    }
}
impl InteractionElementOffset for Click {
    fn element_coordinates(&self) -> ElementPoint {
        ElementPoint::new(0.0, 0.0)
    }
}
impl ModifiersInteraction for Click {
    fn modifiers(&self) -> Modifiers {
        Modifiers::empty()
    }
}
impl PointerInteraction for Click {
    fn trigger_button(&self) -> Option<MouseButton> {
        Some(MouseButton::Primary)
    }
    fn held_buttons(&self) -> MouseButtonSet {
        MouseButtonSet::empty()
    }
}
impl HasMouseData for Click {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

/// Turns every event a test sends into a [`Click`]; a test only clicks.
pub struct Clicks;

macro_rules! never {
    ($($name:ident -> $data:ty),* $(,)?) => {
        $(fn $name(&self, _: &PlatformEventData) -> $data { unreachable!("the test only clicks") })*
    };
}

impl HtmlEventConverter for Clicks {
    fn convert_mouse_data(&self, _: &PlatformEventData) -> MouseData {
        MouseData::new(Click)
    }
    never!(
        convert_animation_data -> AnimationData, convert_cancel_data -> CancelData, convert_clipboard_data -> ClipboardData,
        convert_composition_data -> CompositionData, convert_drag_data -> DragData, convert_focus_data -> FocusData,
        convert_form_data -> FormData, convert_image_data -> ImageData, convert_keyboard_data -> KeyboardData,
        convert_media_data -> MediaData, convert_mounted_data -> MountedData, convert_pointer_data -> PointerData,
        convert_resize_data -> ResizeData, convert_scroll_data -> ScrollData, convert_selection_data -> SelectionData,
        convert_toggle_data -> ToggleData, convert_touch_data -> TouchData, convert_transition_data -> TransitionData,
        convert_visible_data -> VisibleData, convert_wheel_data -> WheelData,
    );
}

/// The changing texts the first render of a component draws.
pub struct Drawn {
    pub texts: Vec<String>,
}

impl Drawn {
    pub fn says(&self, text: &str) -> bool {
        self.texts.iter().any(|t| t == text)
    }
}

/// Render `app` once and read what it draws.
pub fn drawn(app: fn() -> Element) -> Drawn {
    let mut dom = VirtualDom::new(app);
    let mut first = Mutations::default();
    dom.rebuild(&mut first);
    texts(first)
}

/// The changing values that the first render of `app` gives the attribute `name`, in the order it draws them.
pub fn attributes(app: fn() -> Element, name: &str) -> Vec<String> {
    let mut first = Mutations::default();
    VirtualDom::new(app).rebuild(&mut first);
    let value = |edit| match edit {
        Mutation::SetAttribute {
            name: of,
            value: AttributeValue::Text(value),
            ..
        } if of == name => Some(value),
        _ => None,
    };
    first.edits.into_iter().filter_map(value).collect()
}

/// The changing texts that `edits` put on the page.
fn texts(edits: Mutations) -> Drawn {
    let text = |edit| match edit {
        Mutation::CreateTextNode { value, .. } => Some(value),
        _ => None,
    };
    Drawn {
        texts: edits.edits.into_iter().filter_map(text).collect(),
    }
}

/// The elements that answer a click, in the order the page drew them.
fn click_targets(edits: &Mutations) -> Vec<ElementId> {
    edits
        .edits
        .iter()
        .filter_map(|m| match m {
            Mutation::NewEventListener { name, id } if name == "click" => Some(*id),
            _ => None,
        })
        .collect()
}

/// Render `app` once and press the `nth` element that answers a click. Returns false when the page has no such element.
pub fn press(app: fn() -> Element, nth: usize) -> bool {
    pressed(app, nth).is_some()
}

/// [`press`], then let the page finish what the click started: the texts it draws after the click, and what `read` finds in the page's
/// own state then. None when the page has no such element.
pub fn press_then<T>(
    app: fn() -> Element,
    nth: usize,
    read: impl FnOnce() -> T,
) -> Option<(Drawn, T)> {
    let mut dom = pressed(app, nth)?;
    let mut after = Mutations::default();
    for _ in 0..3 {
        dom.process_events();
        dom.render_immediate(&mut after);
    }
    Some((texts(after), dom.in_scope(ScopeId::APP, read)))
}

/// The page of `app` after the click on its `nth` element that answers one.
fn pressed(app: fn() -> Element, nth: usize) -> Option<VirtualDom> {
    set_event_converter(Box::new(Clicks));
    let mut dom = VirtualDom::new(app);
    let mut first = Mutations::default();
    dom.rebuild(&mut first);
    let target = click_targets(&first).get(nth).copied()?;
    let click: Rc<dyn std::any::Any> = Rc::new(PlatformEventData::new(Box::new(())));
    dom.runtime()
        .handle_event("click", Event::new(click, true), target);
    Some(dom)
}
