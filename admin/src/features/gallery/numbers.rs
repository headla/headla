//! Gallery: the number and range controls (NumberInput, Slider, RangeSlider).

use super::{Demo, Labelled, Section};
use crate::components::{NumberInput, RangeSlider, Slider};
use dioxus::prelude::*;

#[component]
fn NumberDemos() -> Element {
    let (mut qty, mut price) = (
        use_signal(|| "3".to_string()),
        use_signal(|| "12.50".to_string()),
    );
    rsx! {
        Demo { title: "Whole numbers from 0 to 10, with steppers",
            Labelled { label: "Quantity", for_id: "g-number-field",
                NumberInput { value: qty(), min: "0", max: "10", id: "g-number-field", placeholder: "0 to 10", testid: "g-number", onchange: move |v: String| qty.set(v) }
            }
        }
        Demo { title: "Decimals in your locale, steps of 0.5",
            Labelled { label: "Price", for_id: "g-number-decimal-field",
                NumberInput { value: price(), step: "0.5", id: "g-number-decimal-field", testid: "g-number-decimal", onchange: move |v: String| price.set(v) }
            }
        }
        Demo { title: "Number, disabled",
            Labelled { label: "Quantity", for_id: "g-number-disabled-field",
                NumberInput { value: "3", disabled: true, id: "g-number-disabled-field", testid: "g-number-disabled", onchange: |_| {} }
            }
        }
        Demo { title: "Number, read-only",
            Labelled { label: "Quantity", for_id: "g-number-readonly-field",
                NumberInput { value: "3", readonly: true, id: "g-number-readonly-field", testid: "g-number-readonly", onchange: |_| {} }
            }
        }
        Demo { title: "Number, invalid",
            Labelled { label: "Quantity", for_id: "g-number-invalid-field", error: "Enter a number from 0 to 10.",
                NumberInput { value: "", invalid: true, min: "0", max: "10", id: "g-number-invalid-field", placeholder: "0 to 10", testid: "g-number-invalid", onchange: |_| {} }
            }
        }
    }
}

#[component]
fn SliderDemos() -> Element {
    let (mut volume, mut low, mut high) = (
        use_signal(|| 40.0),
        use_signal(|| 20.0),
        use_signal(|| 70.0),
    );
    let mut level = use_signal(|| Some(3.0));
    rsx! {
        Demo { title: "Slider: arrows, Home, End, Page Up and Down",
            Slider { value: volume(), label: "Volume", testid: "g-slider", onchange: move |v: f64| volume.set(v) }
        }
        Demo { title: "Steps of one from 0 to 10, can be cleared",
            Slider { value: level().unwrap_or(0.0), unset: level().is_none(), max: 10.0, label: "Level", testid: "g-slider-steps",
                onchange: move |v: f64| level.set(Some(v)), onclear: move |()| level.set(None) }
        }
        Demo { title: "Range slider: two thumbs that keep their order",
            RangeSlider { low: low(), high: high(), label: "Price", testid: "g-range-slider", step: 5.0, onchange: move |(a, b): (f64, f64)| { low.set(a); high.set(b); } }
        }
        Demo { title: "Slider, disabled",
            Slider { value: 60.0, label: "Disabled volume", disabled: true, testid: "g-slider-disabled", onchange: |_| {} }
        }
    }
}

#[component]
pub fn NumberSections() -> Element {
    rsx! {
        Section { id: "numbers", title: "Number input", note: "Typed in the locale's decimal form, with a lowest value, a highest value and a step.", NumberDemos {} }
        Section { id: "sliders", title: "Slider and range slider", note: "A value or a range on a track.", SliderDemos {} }
    }
}
