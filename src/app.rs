// SPDX-License-Identifier: MPL-2.0

use std::collections::{HashMap, HashSet};

use cosmic::iced::alignment::Vertical;
use cosmic::iced::keyboard::key::{Key, Named};
use cosmic::iced::keyboard::Location;
use cosmic::iced::widget::scrollable;
use cosmic::iced::{Event, Length, Subscription, event, keyboard, window};
use cosmic::prelude::*;
use cosmic::widget::{self, text_input};

use crate::currency::{self, Conversion};

const APP_ICON: &[u8] = include_bytes!("../resources/icons/hicolor/scalable/apps/icon.svg");

#[derive(Clone, Debug)]
struct Entry {
    expr: String,
    result: String,
}

pub struct AppModel {
    core: cosmic::Core,
    input: String,
    history: Vec<Entry>,
    /// `Some(i)` while browsing history with arrow keys; `None` while typing fresh input.
    browse: Option<usize>,
    input_id: widget::Id,
    history_id: widget::Id,
    rates: currency::Cache,
    inflight: HashSet<String>,
    pending: Vec<Conversion>,
}

#[derive(Clone, Debug)]
pub enum Message {
    Input(String),
    Submit(String),
    HistoryUp,
    HistoryDown,
    FocusInput,
    CopyResult(usize),
    RatesFetched(String, Result<HashMap<String, f64>, String>),
}

const ALLOWED: &str =
    "0123456789.,+-*/()%^ \tabcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ";

fn sanitize(s: &str) -> String {
    s.chars().filter(|c| ALLOWED.contains(*c)).collect()
}

fn normalize_for_eval(s: &str) -> String {
    let s = s.replace(',', ".");
    let trimmed = s
        .trim()
        .trim_end_matches(|c: char| matches!(c, '+' | '-' | '*' | '/' | '^' | '%'));
    match trimmed.chars().next() {
        Some('+' | '*' | '/' | '^' | '%') => format!("0{trimmed}"),
        _ => trimmed.to_string(),
    }
}

impl AppModel {
    fn scroll_history_end(&self) -> Task<cosmic::Action<Message>> {
        scrollable::snap_to(
            self.history_id.clone(),
            scrollable::RelativeOffset::END.into(),
        )
        .map(cosmic::Action::App)
    }

    fn after_submit(&mut self, prefill: &str) -> Task<cosmic::Action<Message>> {
        self.input = prefill.to_string();
        self.browse = None;
        Task::batch([
            self.scroll_history_end(),
            text_input::move_cursor_to_end(self.input_id.clone()).map(cosmic::Action::App),
        ])
    }
}

impl cosmic::Application for AppModel {
    type Executor = cosmic::executor::Default;
    type Flags = ();
    type Message = Message;

    const APP_ID: &'static str = "com.lukastrumm.CosmicCalc";

    fn core(&self) -> &cosmic::Core {
        &self.core
    }

    fn core_mut(&mut self) -> &mut cosmic::Core {
        &mut self.core
    }

    fn init(core: cosmic::Core, _flags: ()) -> (Self, Task<cosmic::Action<Message>>) {
        let input_id = widget::Id::unique();
        let history_id = widget::Id::unique();
        let mut app = AppModel {
            core,
            input: String::new(),
            history: Vec::new(),
            browse: None,
            input_id: input_id.clone(),
            history_id,
            rates: currency::load_cache(),
            inflight: HashSet::new(),
            pending: Vec::new(),
        };
        let title_task = if let Some(id) = app.core.main_window_id() {
            app.set_window_title("Cosmic Calc".to_string(), id)
        } else {
            Task::none()
        };
        let focus_task = text_input::focus(input_id).map(cosmic::Action::App);
        let task = Task::batch([title_task, focus_task]);
        (app, task)
    }

    fn header_start(&self) -> Vec<Element<'_, Self::Message>> {
        vec![
            widget::icon::from_svg_bytes(APP_ICON)
                .symbolic(false)
                .icon()
                .size(24)
                .into(),
        ]
    }

    fn header_center(&self) -> Vec<Element<'_, Self::Message>> {
        vec![widget::text::heading("Cosmic Calc").into()]
    }

    fn view(&self) -> Element<'_, Message> {
        let spacing = cosmic::theme::spacing();
        let space_xxs = spacing.space_xxs;
        let space_s = spacing.space_s;
        let space_l = spacing.space_l;

        let mut hist_col = widget::column::with_capacity(self.history.len())
            .spacing(space_l)
            .width(Length::Fill);

        for (i, e) in self.history.iter().enumerate() {
            let highlighted = self.browse == Some(i);
            let marker = if highlighted { "▸ " } else { "  " };
            let result_btn = widget::button::custom(
                widget::text::title4(format!("  = {}", e.result)).width(Length::Shrink),
            )
            .class(cosmic::theme::Button::Link)
            .on_press(Message::CopyResult(i))
            .padding(0);
            let block = widget::column::with_capacity(2)
                .push(widget::text(format!("{marker}{}", e.expr)).size(16.0))
                .push(result_btn)
                .spacing(space_xxs)
                .width(Length::Fill);
            hist_col = hist_col.push(block);
        }

        let history_scroll = widget::scrollable(
            widget::container(hist_col)
                .width(Length::Fill)
                .height(Length::Fill)
                .align_y(Vertical::Bottom)
                .padding(space_s),
        )
        .id(self.history_id.clone())
        .height(Length::Fill)
        .width(Length::Fill);

        let input_field = widget::inline_input("", &self.input)
            .id(self.input_id.clone())
            .on_input(Message::Input)
            .on_submit(Message::Submit)
            .size(28.0)
            .padding(space_s)
            .width(Length::Fill);

        widget::column::with_capacity(2)
            .push(history_scroll)
            .push(input_field)
            .width(Length::Fill)
            .height(Length::Fill)
            .spacing(space_s)
            .padding(space_s)
            .into()
    }

    fn subscription(&self) -> Subscription<Message> {
        event::listen_with(|ev, _status, _window| match ev {
            Event::Keyboard(keyboard::Event::KeyPressed {
                key: Key::Named(Named::ArrowUp),
                location: Location::Standard,
                ..
            }) => Some(Message::HistoryUp),
            Event::Keyboard(keyboard::Event::KeyPressed {
                key: Key::Named(Named::ArrowDown),
                location: Location::Standard,
                ..
            }) => Some(Message::HistoryDown),
            Event::Window(window::Event::Opened { .. }) => Some(Message::FocusInput),
            _ => None,
        })
    }

    fn update(&mut self, message: Message) -> Task<cosmic::Action<Message>> {
        match message {
            Message::FocusInput => {
                return text_input::focus(self.input_id.clone()).map(cosmic::Action::App);
            }
            Message::Input(s) => {
                self.input = sanitize(&s);
                self.browse = None;
            }
            Message::Submit(s) => {
                let expr = sanitize(&s).trim().to_string();
                if expr.is_empty() {
                    return Task::none();
                }

                if let Some(conv) = currency::parse(&expr) {
                    if conv.from == conv.to {
                        let result = currency::format_amount(conv.amount, &conv.to);
                        self.history.push(Entry {
                            expr: expr.clone(),
                            result: result.clone(),
                        });
                        return self.after_submit(&result);
                    }
                    if let Some(rates) = currency::lookup(&self.rates, &conv.from) {
                        if let Some(rate) = rates.get(&conv.to) {
                            let value = conv.amount * rate;
                            let result = currency::format_amount(value, &conv.to);
                            self.history.push(Entry {
                                expr: expr.clone(),
                                result: result.clone(),
                            });
                            return self.after_submit(&result);
                        }
                    }
                    self.pending.push(conv.clone());
                    self.input.clear();
                    self.browse = None;
                    if self.inflight.insert(conv.from.clone()) {
                        let base = conv.from.clone();
                        return Task::perform(currency::fetch_base(base.clone()), move |r| {
                            cosmic::Action::App(Message::RatesFetched(base.clone(), r))
                        });
                    }
                    return Task::none();
                }

                let normalized = normalize_for_eval(&expr);
                if normalized.is_empty() {
                    return Task::none();
                }
                match meval::eval_str(&normalized) {
                    Ok(v) => {
                        let result = format_num(v);
                        self.history.push(Entry {
                            expr,
                            result: result.clone(),
                        });
                        return self.after_submit(&result);
                    }
                    Err(_) => {
                        // Incomplete or invalid expression: keep the input intact
                        // for editing and don't pollute the history with errors.
                    }
                }
            }
            Message::RatesFetched(base, result) => {
                self.inflight.remove(&base);
                match result {
                    Ok(rates) => {
                        currency::insert(&mut self.rates, base.clone(), rates);
                        currency::save_cache(&self.rates);
                        let prev = std::mem::take(&mut self.pending);
                        let mut last_result: Option<String> = None;
                        for c in prev {
                            if c.from != base {
                                self.pending.push(c);
                                continue;
                            }
                            let rate_opt = self
                                .rates
                                .get(&c.from)
                                .and_then(|cb| cb.rates.get(&c.to).copied());
                            if let Some(rate) = rate_opt {
                                let value = c.amount * rate;
                                let result = currency::format_amount(value, &c.to);
                                self.history.push(Entry {
                                    expr: c.raw,
                                    result: result.clone(),
                                });
                                last_result = Some(result);
                            }
                        }
                        if let Some(r) = last_result {
                            return self.after_submit(&r);
                        }
                    }
                    Err(_) => {
                        if self.input.is_empty() {
                            if let Some(c) = self.pending.iter().rev().find(|c| c.from == base) {
                                self.input = c.raw.clone();
                            }
                        }
                        self.pending.retain(|c| c.from != base);
                    }
                }
            }
            Message::HistoryUp => {
                if self.history.is_empty() {
                    return Task::none();
                }
                let new_idx = match self.browse {
                    None => self.history.len() - 1,
                    Some(0) => 0,
                    Some(i) => i - 1,
                };
                self.browse = Some(new_idx);
                self.input = self.history[new_idx].expr.clone();
                return text_input::move_cursor_to_end(self.input_id.clone())
                    .map(cosmic::Action::App);
            }
            Message::CopyResult(i) => {
                if let Some(e) = self.history.get(i) {
                    return cosmic::iced::clipboard::write::<cosmic::Action<Message>>(
                        e.result.clone(),
                    );
                }
            }
            Message::HistoryDown => {
                if let Some(i) = self.browse {
                    if i + 1 >= self.history.len() {
                        self.browse = None;
                        self.input.clear();
                    } else {
                        self.browse = Some(i + 1);
                        self.input = self.history[i + 1].expr.clone();
                        return text_input::move_cursor_to_end(self.input_id.clone())
                            .map(cosmic::Action::App);
                    }
                }
            }
        }
        Task::none()
    }
}

fn format_num(v: f64) -> String {
    if v.is_finite() && v.fract() == 0.0 && v.abs() < 1e16 {
        format!("{}", v as i64)
    } else {
        format!("{v}")
    }
}
