# /// script
# requires-python = ">=3.10"
# dependencies = [
#     "textual>=0.79",
# ]
# ///
"""
Textual-side mirror of `examples/form/src/main.rs`.

Same palette, same structure (Name field → Email field → Checkbox →
Submit button → status line), same default border style on the inputs
(`tall $border-blurred`, swapped to `$border` on focus). Run it next to
`cargo run -p form` to compare the rendered border / padding / fill
pixel-by-pixel.

Run:
    uv run examples/form_textual/form.py
"""

from __future__ import annotations

from textual.app import App, ComposeResult
from textual.containers import Horizontal, Vertical
from textual.widgets import Button, Checkbox, Input, Label, Static


class FormApp(App[None]):
    """Two text fields + checkbox + submit, mirroring the kou-ui form."""

    # Palette copied from `examples/form/src/main.rs`:
    #   APP_BG       = rgb(20, 20, 30)   → #14141e
    #   FIELD_BG     = rgb(40, 40, 55)   → #282837
    #   FIELD_BORDER = rgb(70, 75, 95)   → #464b5f
    #   SUBMIT_BG    = rgb(60, 140, 80)  → #3c8c50
    #   CHECKBOX_BG  = rgb(60, 95, 145)  → #3c5f91
    CSS = """
    Screen {
        background: #14141e;
        color: white;
    }

    Label, Static {
        background: transparent;
        color: white;
    }

    Input {
        background: #282837;
        color: white;
        border: tall #464b5f;
    }
    Input:focus {
        border: tall #b4befe;
    }

    Checkbox {
        background: #3c5f91;
        color: white;
        border: none;
        padding: 0 1;
        height: 1;
    }

    #submit {
        background: #3c8c50;
        color: white;
        border: none;
        height: 3;
        width: 100%;
        content-align: center middle;
    }

    #status {
        margin-top: 1;
        color: white;
    }

    # .gap {
    #     margin-bottom: 1;
    # }
    """

    def compose(self) -> ComposeResult:
        with Vertical():
            yield Label("Name:")
            yield Input(placeholder="Your name", id="name", classes="gap")

            yield Label("Email:")
            yield Input(placeholder="[email protected]", id="email", classes="gap")

            with Horizontal(classes="gap"):
                yield Checkbox("", id="subscribe")
                yield Static(" Subscribe to newsletter")

            yield Button("Submit", id="submit")
            yield Static("", id="status")

    def on_button_pressed(self, event: Button.Pressed) -> None:
        if event.button.id != "submit":
            return
        self._submit()

    def on_input_submitted(self, event: Input.Submitted) -> None:
        # Enter inside any field also submits — same as the kou-ui form.
        self._submit()

    def _submit(self) -> None:
        name = self.query_one("#name", Input).value
        email = self.query_one("#email", Input).value
        subscribed = self.query_one("#subscribe", Checkbox).value
        self.query_one("#status", Static).update(
            f"Submitted: name={name}, email={email}, subscribed={subscribed}"
        )


if __name__ == "__main__":
    FormApp().run()
