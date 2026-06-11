//! libcosmic GUI: a keyboard-first launcher for Chromium profiles.
//!
//! Layout: a search field on top, a recency-sorted, fuzzy-filtered list of
//! `Profile — Browser` rows below, and a status line at the bottom. Enter
//! launches the highlighted profile; the window stays open ("launch & stay").

use crate::discovery::{self, Browser};
use crate::launch;
use crate::profile::{self, Profile};

use cosmic::app::{Core, Settings, Task};
use cosmic::iced::alignment::{Horizontal, Vertical};
use cosmic::iced::event::{self, Event};
use cosmic::iced::keyboard::{key::Named, Event as KeyEvent, Key};
use cosmic::iced::{Background, Border, Color, Length, Shadow, Size, Subscription};
use cosmic::widget;
use cosmic::{Application, Element};

const APP_ID: &str = "io.github.odd.OddProfile";

/// Run the GUI event loop.
pub fn run() -> cosmic::iced::Result {
    use cosmic::iced::core::layout::Limits;

    // Fixed size (min == max). COSMIC's autotiling treats a non-resizable,
    // fixed-size toplevel as a floating window, so the launcher pops up
    // floating instead of being tiled into the workspace layout.
    const W: f32 = 440.0;
    const H: f32 = 560.0;
    let settings = Settings::default()
        .size(Size::new(W, H))
        .size_limits(
            Limits::NONE
                .min_width(W)
                .max_width(W)
                .min_height(H)
                .max_height(H),
        )
        .resizable(None);
    cosmic::app::run::<App>(settings, ())
}

/// A launchable (browser, profile) pair plus a precomputed search key.
#[derive(Clone)]
struct Target {
    browser: Browser,
    profile: Profile,
    /// Lowercased "name browser" string used for fuzzy matching.
    search_key: String,
}

/// Build the flat, recency-sorted list of all profiles across all browsers.
fn load_targets() -> Vec<Target> {
    let mut targets = Vec::new();
    for browser in discovery::discover() {
        let Ok(profiles) = profile::load_profiles(&browser) else {
            continue;
        };
        for p in profiles {
            let search_key = format!("{} {}", p.name, browser.display_name).to_lowercase();
            targets.push(Target {
                browser: browser.clone(),
                profile: p,
                search_key,
            });
        }
    }
    targets.sort_by(|a, b| b.profile.active_time.total_cmp(&a.profile.active_time));
    targets
}

/// Case-insensitive subsequence fuzzy match: every char of `query` appears in
/// `haystack` in order. Empty query matches everything.
fn fuzzy_matches(haystack: &str, query_lower: &str) -> bool {
    if query_lower.is_empty() {
        return true;
    }
    let mut q = query_lower.chars().peekable();
    for c in haystack.chars() {
        if let Some(&qc) = q.peek() {
            if c == qc {
                q.next();
            }
        } else {
            break;
        }
    }
    q.peek().is_none()
}

/// Pick black or white text for legibility on a colored background.
fn readable_on(r: u8, g: u8, b: u8) -> Color {
    let luma = 0.299 * r as f32 + 0.587 * g as f32 + 0.114 * b as f32;
    if luma > 140.0 {
        Color::BLACK
    } else {
        Color::WHITE
    }
}

/// A small rounded badge showing the profile's initial in its accent color.
fn avatar<'a>(profile: &Profile) -> Element<'a, Message> {
    let initial = profile
        .name
        .chars()
        .next()
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| "?".to_string());
    let (r, g, b) = profile.color.unwrap_or((0x6b, 0x6b, 0x6b));
    let bg = Color::from_rgb8(r, g, b);
    let fg = readable_on(r, g, b);

    widget::container(widget::text(initial).size(14))
        .width(Length::Fixed(28.0))
        .height(Length::Fixed(28.0))
        .align_x(Horizontal::Center)
        .align_y(Vertical::Center)
        .class(cosmic::theme::Container::custom(move |_theme| {
            cosmic::iced::widget::container::Style {
                icon_color: None,
                text_color: Some(fg),
                background: Some(Background::Color(bg)),
                border: Border::default().rounded(8.0),
                shadow: Shadow::default(),
                snap: false,
            }
        }))
        .into()
}

pub struct App {
    core: Core,
    targets: Vec<Target>,
    /// Indices into `targets` that currently match the query, in display order.
    filtered: Vec<usize>,
    query: String,
    /// Selection index into `filtered`.
    selected: usize,
    status: String,
    input_id: widget::Id,
}

#[derive(Debug, Clone)]
pub enum Message {
    SearchChanged(String),
    MoveUp,
    MoveDown,
    LaunchSelected,
    LaunchIndex(usize),
    Reload,
    Quit,
}

impl App {
    fn recompute_filter(&mut self) {
        let q = self.query.to_lowercase();
        self.filtered = self
            .targets
            .iter()
            .enumerate()
            .filter(|(_, t)| fuzzy_matches(&t.search_key, &q))
            .map(|(i, _)| i)
            .collect();
        self.selected = 0;
    }

    fn do_launch(&mut self, target_idx: usize) -> Task<Message> {
        if let Some(t) = self.targets.get(target_idx) {
            match launch::launch(&t.browser, &t.profile) {
                // Launched successfully — quit so the launcher gets out of the way.
                Ok(()) => std::process::exit(0),
                // Stay open on failure so the error is visible.
                Err(e) => self.status = format!("Failed: {e}"),
            }
        }
        Task::none()
    }
}

impl Application for App {
    type Executor = cosmic::executor::Default;
    type Flags = ();
    type Message = Message;
    const APP_ID: &'static str = APP_ID;

    fn core(&self) -> &Core {
        &self.core
    }

    fn core_mut(&mut self) -> &mut Core {
        &mut self.core
    }

    fn init(core: Core, _flags: Self::Flags) -> (Self, Task<Self::Message>) {
        let targets = load_targets();
        let status = if targets.is_empty() {
            "No chromium-based browsers found.".to_string()
        } else {
            format!("{} profiles", targets.len())
        };
        let input_id = widget::Id::unique();
        let mut app = App {
            core,
            targets,
            filtered: Vec::new(),
            query: String::new(),
            selected: 0,
            status,
            input_id: input_id.clone(),
        };
        app.recompute_filter();
        (app, widget::text_input::focus(input_id))
    }

    fn update(&mut self, message: Self::Message) -> Task<Self::Message> {
        match message {
            Message::SearchChanged(q) => {
                self.query = q;
                self.recompute_filter();
                Task::none()
            }
            Message::MoveUp => {
                if self.selected > 0 {
                    self.selected -= 1;
                }
                Task::none()
            }
            Message::MoveDown => {
                if self.selected + 1 < self.filtered.len() {
                    self.selected += 1;
                }
                Task::none()
            }
            Message::LaunchSelected => {
                if let Some(&idx) = self.filtered.get(self.selected) {
                    return self.do_launch(idx);
                }
                Task::none()
            }
            Message::LaunchIndex(idx) => self.do_launch(idx),
            Message::Reload => {
                self.targets = load_targets();
                self.recompute_filter();
                self.status = format!("{} profiles", self.targets.len());
                Task::none()
            }
            Message::Quit => std::process::exit(0),
        }
    }

    fn subscription(&self) -> Subscription<Self::Message> {
        // Enter is handled by the search field's on_submit (avoids double-fire).
        event::listen_with(|ev, _status, _id| match ev {
            Event::Keyboard(KeyEvent::KeyPressed { key, .. }) => match key {
                Key::Named(Named::ArrowUp) => Some(Message::MoveUp),
                Key::Named(Named::ArrowDown) => Some(Message::MoveDown),
                Key::Named(Named::Escape) => Some(Message::Quit),
                Key::Named(Named::F5) => Some(Message::Reload),
                _ => None,
            },
            _ => None,
        })
    }

    fn view(&self) -> Element<'_, Self::Message> {
        let spacing = cosmic::theme::spacing();

        let search = widget::text_input::search_input("Search profiles…", &self.query)
            .id(self.input_id.clone())
            .on_input(Message::SearchChanged)
            .on_submit(|_| Message::LaunchSelected);

        let mut list = widget::Column::new().spacing(spacing.space_xxs);
        if self.filtered.is_empty() {
            list = list.push(widget::text::body("No matches"));
        } else {
            for (row, &target_idx) in self.filtered.iter().enumerate() {
                let t = &self.targets[target_idx];
                let is_selected = row == self.selected;

                let label = widget::Row::new()
                    .spacing(spacing.space_xs)
                    .align_y(Vertical::Center)
                    .push(avatar(&t.profile))
                    .push(widget::text::body(t.profile.name.clone()))
                    .push(widget::Space::new().width(Length::Fill))
                    .push(
                        widget::icon::from_name(t.browser.icon_name.as_str())
                            .size(18)
                            .icon(),
                    )
                    .push(widget::text::caption(t.browser.display_name.as_str()));

                let style = if is_selected {
                    cosmic::theme::Button::Suggested
                } else {
                    cosmic::theme::Button::Text
                };

                let button = widget::button::custom(label)
                    .width(Length::Fill)
                    .class(style)
                    .on_press(Message::LaunchIndex(target_idx));

                list = list.push(button);
            }
        }

        let content = widget::Column::new()
            .spacing(spacing.space_s)
            .padding(spacing.space_s)
            .push(search)
            .push(widget::scrollable(list).height(Length::Fill))
            .push(widget::text::caption(self.status.as_str()));

        widget::container(content)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }
}

#[cfg(test)]
mod tests {
    use super::fuzzy_matches;

    #[test]
    fn empty_query_matches_all() {
        assert!(fuzzy_matches("work chromium", ""));
    }

    #[test]
    fn subsequence_matches() {
        assert!(fuzzy_matches("work chromium", "wo"));
        assert!(fuzzy_matches("work chromium", "wc")); // across words
        assert!(fuzzy_matches("google", "gl"));
    }

    #[test]
    fn non_subsequence_rejected() {
        assert!(!fuzzy_matches("work", "wx"));
        assert!(!fuzzy_matches("ai", "xyz"));
    }
}
