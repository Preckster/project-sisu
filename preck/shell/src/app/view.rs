// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the window draws: the toolbar, the tab row, the page area and the panels over it.

use iced::widget::{center, column};

use super::*;
use crate::group_row::Hit;
use crate::icons::{Icon, Picture};
use crate::look::Role;
use crate::resting_view::RestingText;
use crate::{group_row, resting};

impl App {
    /// What the system says, with the person's own light or dark in the place of the system's.
    fn chosen_system(&self) -> look::System {
        look::System {
            dark: settings_window::dark(&self.loaded.profile, &self.context, self.system.dark),
            ..self.system
        }
    }

    /// Which variant the window is drawn in.
    pub(super) fn variant(&self) -> look::Variant {
        look::variant(self.options.colours, &self.chosen_system())
    }

    /// Draws in the colours that `--colours`, `--palette`, Settings and the system now call for.
    pub(super) fn restyle(&mut self) {
        let scheme = self
            .options
            .palette
            .unwrap_or_else(|| settings_window::palette(&self.loaded.profile, &self.context));
        self.paint = Paint::new(look::Colours::new(scheme, self.variant(), &self.system));
        self.show_rings();
    }

    pub(super) fn view(&self) -> Element<'_, Message> {
        let tab = self.tabs.active();
        let paint = self.paint;
        // The same state the accessibility tree is made from, so that what is drawn and what is
        // described are the same thing.
        let state = self.access_state();

        // The row of tabs. It is its own part of the layout, so that moving it into the title bar
        // later is a change to this one row.
        let focus = state.focus;
        // Made now: what the page shows takes parts of the state with it.
        let tab_menu = self.tab_menu_layer(&state);
        // While a question is open, a press anywhere in the toolbar closes it (rule PK9). The
        // widgets are the same with or without the question, so that the address field keeps its
        // state when the question appears.
        // The same for the menu, which a press anywhere else closes (rule MN11). The line, the
        // find bar and the labels beside the site button only close the menu.
        let close_menu = state.menu.is_some().then_some(Message::CloseMenu);
        let outside = close_menu
            .clone()
            .or_else(|| state.question.is_some().then_some(Message::OutsideQuestion));
        let groups = self.group_labels();
        let tab_row = watch(
            tab_view::tab_row(
                paint,
                &tab_view::Tabs {
                    labels: &state.tabs,
                    shown: state.active_tab,
                    keyboard: match focus {
                        Focus::Tab(index) => Some(index),
                        _ => None,
                    },
                    button_keyboard: focus == Focus::Button(Command::NewTab),
                    scale: self.pixel_scale(),
                    marks: &self.tab_marks(),
                    pointed: self.pointed_tab(),
                    hints: tab_menu.is_none(),
                    groups: &groups,
                    label_keyboard: match focus {
                        Focus::Group(id) => Some(id),
                        _ => None,
                    },
                },
                &self.tab_strip(&groups),
                &tab_view::Handlers {
                    moved: Message::TabsMoved,
                    pressed: Message::TabsPressed,
                    released: Message::TabsReleased,
                    middle: Message::TabsMiddle,
                    left: Message::TabsLeft,
                    close: Message::CloseTab,
                    scrolled: Message::TabsScrolled,
                    open: Message::Pressed(Command::NewTab),
                    context: Message::Chrome(ChromeMessage::RightPressOnControl),
                    tab_context: Message::TabsContext,
                },
            ),
            outside.clone(),
        );

        let no_words = !crate::toolbar::has_download_words(self.window_width);
        let scale = self.pixel_scale();
        let history = |command, icon, size| {
            watch(
                icon_button(
                    paint,
                    command,
                    Picture::new(icon, size, scale),
                    state.enabled(command),
                    focus == Focus::Button(command),
                ),
                outside.clone(),
            )
        };
        // The address field: the site button, the address, the zoom and the star in one box
        // (sketches 1 and 12).
        let mut field = row![site_view::site_button(
            paint,
            &state.site,
            scale,
            focus == Focus::Site,
            Message::SiteButton,
        )]
        .height(Fill)
        .align_y(iced::Center);
        // Beside the site button, the question in a few words while one is open (rule PQ5), or
        // the label after a blocked request (rule PA6).
        // In a narrow window the whole of a label gives way to its picture.
        let width = self.window_width;
        if let Some(question) = &state.question {
            field = field.push(watch(
                question_view::label(
                    paint,
                    question.label,
                    false,
                    question_view::QUESTION_LABEL_ID,
                    Message::QuestionLabel,
                    question_view::picture(question.label, width, scale),
                ),
                close_menu.clone(),
            ));
        } else if let Some(blocked) = &state.blocked {
            field = field.push(watch(
                question_view::label(
                    paint,
                    blocked,
                    focus == Focus::Blocked,
                    question_view::BLOCKED_ID,
                    Message::BlockedLabel,
                    question_view::picture(blocked, width, scale),
                ),
                close_menu.clone(),
            ));
        }
        // At rest the address is drawn over the field's own text: the site name strong, the
        // rest dim, no scheme. With the keyboard the whole address is there, and so is text that
        // was typed and not sent (rule D15).
        let resting = resting::rests(focus == Focus::Address, tab.address_edited, &tab.address);
        let padding = iced::Padding {
            top: look::FIELD_PADDING,
            bottom: look::FIELD_PADDING,
            ..iced::Padding::new(look::RING_WIDTH + look::RING_GAP)
        };
        let mut words = Stack::new()
            .push(watched(
                ADDRESS_ID,
                &tab.address,
                text_input(strings::ADDRESS_PLACEHOLDER, &tab.address)
                    .on_input(Message::AddressEdited)
                    .on_submit(Message::Command(Command::GoToAddress))
                    .size(look::TEXT)
                    .padding(padding)
                    .style(paint.address_text(resting)),
            ))
            .width(Fill);
        if resting {
            words = words.push(
                container(RestingText {
                    address: resting::resting(&tab.address),
                    dim: paint.colour(Role::Placeholder),
                })
                .padding(padding),
            );
        }
        field = field.push(watch(words, outside.clone()));
        if let Some(indicator) = state.zoom {
            field = field.push(watch(
                self.zoom_button(indicator, focus == Focus::Button(Command::ZoomReset)),
                outside.clone(),
            ));
        }
        field = field.push(watch(
            bookmarks_view::star(
                paint,
                state.star.kept,
                scale,
                state.star.available,
                focus == Focus::Star,
                Message::StarPressed,
            ),
            outside.clone(),
        ));
        let field = address_box(paint, field, focus == Focus::Address);

        let toolbar = row![
            history(Command::Back, Icon::Back, look::ICON_HISTORY),
            history(Command::Forward, Icon::Forward, look::ICON_HISTORY),
            // While a page loads, the same button in the same place stops the load (NG1).
            if state.stop {
                watch(
                    stop_button(paint, focus == Focus::Button(Command::Reload), scale),
                    outside.clone(),
                )
            } else {
                history(Command::Reload, Icon::Reload, look::ICON_RELOAD)
            },
            field,
        ]
        .align_y(iced::Center);
        // The downloads button, after the address field, from the first download (rule DL5).
        let toolbar = match &state.downloads {
            Some(bar) => toolbar.push(watch(
                download_view::button_of(
                    paint,
                    bar,
                    no_words,
                    scale,
                    matches!(focus, Focus::Downloads),
                    Message::DownloadsButton,
                ),
                outside.clone(),
            )),
            None => toolbar,
        };
        // The menu button, the last of the toolbar, at every width (rule MN1). While the menu is
        // open it is not watched: its own press closes the menu. A press on it closes a question
        // (rule PK9).
        let toolbar = toolbar.push(watch(
            menu_view::menu_button(
                paint,
                state.menu.is_some(),
                state.menu_dot,
                focus == Focus::MenuButton,
                self.pixel_scale(),
                Message::MenuButton,
            ),
            outside.filter(|message| !matches!(message, Message::CloseMenu)),
        ));
        let toolbar = toolbar_box(toolbar);
        // The line that moves along the toolbar's lower edge while a page loads, over the
        // toolbar and taking no room (NG1, NG2).
        let toolbar: Element<'_, Message> = if self.load.shows_the_line() {
            Stack::new()
                .push(toolbar)
                .push(notice_view::loading_bar(
                    paint,
                    self.load_phase,
                    self.less_motion,
                ))
                .width(Fill)
                .into()
        } else {
            toolbar
        };

        // What the window has to say about the page. It is drawn over the page, in its corner, by
        // Iced: the page is a picture inside Iced's own drawing, so anything of the interface
        // can cover it.
        // What fills the page area: the engine's picture, or one of the window's own pages, which
        // are drawn here by Iced and ask the engine for nothing.
        // The stop of a window page that has the keyboard, if one does.
        let stop = match focus {
            Focus::Stop(index) => Some(index),
            _ => None,
        };
        let side_focus = match focus {
            Focus::Side(entry) => Some(entry),
            _ => None,
        };
        let narrow = crate::sidebar::is_narrow(self.window_width);
        // In a narrow window the sidebar is rows that the page scrolls with.
        let rows = state
            .side
            .as_ref()
            .filter(|_| narrow && tab.content != Content::Settings)
            .map(|side| {
                sidebar_view::above(
                    paint,
                    side,
                    side_focus,
                    self.pixel_scale(),
                    Message::SidePressed,
                )
            });
        let content: Element<'_, Message> = match tab.content {
            // A page of ours stands in the place of the engine's page for a load that failed. The
            // engine's own page is not in the window's tree of widgets at all, so no pointer
            // reaches it: its button "Allow certificate temporarily" cannot be pressed.
            Content::Web => match &state.ours {
                Some(screen) => notice_view::page(paint, screen, stop, Message::NoticePressed),
                None => PageView::new(self.frame.as_ref(), self.pixel_scale(), Message::Page)
                    .input(self.page_input_field())
                    .autoscroll(self.autoscroll_sign())
                    .into(),
            },
            Content::Start(StartPage::NewTab) => start_view::new_tab(
                paint,
                &self.pinned,
                self.blocked_days
                    .line(self.site.blocks_anything(), blocked_days::today()),
                self.pixel_scale(),
                stop,
                Message::OpenSite,
            ),
            Content::Start(StartPage::Welcome) => start_view::welcome(
                paint,
                self.site.blocks_anything(),
                self.choices,
                stop,
                Message::Choose,
                Message::Proceed,
                self.pixel_scale(),
            ),
            Content::Settings => match &self.settings {
                Some(page) => settings_view::page(
                    paint,
                    page,
                    &self.settings_items,
                    Message::SettingsAct,
                    settings_view::Around {
                        sidebar: state.side.clone(),
                        focused: side_focus,
                        narrow,
                        scale: self.pixel_scale(),
                        active: focus == Focus::Page,
                        sample: look::variant(
                            self.options.colours,
                            &look::System {
                                contrast: None,
                                ..self.chosen_system()
                            },
                        ),
                        press: Message::SidePressed,
                    },
                ),
                None => Space::new().into(),
            },
            Content::Bookmarks => bookmarks_view::page(
                paint,
                &self.bookmarks,
                &self.bookmarks_items,
                Message::BookmarksAct,
                focus == Focus::Page,
                rows,
                bookmarks_view::Around {
                    narrow,
                    scale: self.pixel_scale(),
                    close: Message::BookmarksMenuClose,
                },
            ),
            Content::History => history_view::page(
                paint,
                &self.history,
                &self.history_items,
                Message::HistoryAct,
                focus == Focus::Page,
                rows,
                history_view::Around {
                    narrow,
                    scale: self.pixel_scale(),
                    close: Message::HistoryMenuClose,
                },
            ),
            // The report page, drawn by the window. The engine is asked for nothing.
            Content::Report => match &state.report {
                Some(screen) => report_view::page(
                    paint,
                    screen,
                    stop,
                    &self.report_text,
                    report_view::Handlers {
                        choose: Message::ReportChoose,
                        tick: Message::ReportTick,
                        describe: Message::ReportDescribe,
                        edit: Message::ReportEdit,
                        press: Message::ReportPressed,
                    },
                    self.pixel_scale(),
                ),
                None => Space::new().into(),
            },
            // The page of downloads, drawn by the window. The engine is asked for nothing.
            Content::Downloads => match &state.downloads_page {
                Some(screen) => {
                    download_view::page(paint, screen, stop, Message::DownloadsPagePressed, rows)
                },
                None => Space::new().into(),
            },
        };
        // The sidebar stands beside the page it is part of; on Settings the page draws it.
        let content = match &state.side {
            Some(side) if !narrow && tab.content != Content::Settings => sidebar_view::beside(
                paint,
                side,
                side_focus,
                self.pixel_scale(),
                Message::SidePressed,
                content,
            ),
            _ => content,
        };
        // A page of the web goes to the window's edges; the window's own pages, among them the
        // one for a load that failed, keep their room, and so does what hangs over the page.
        let find_bar = self.find_row(&state);
        let inset = page_area::inset();
        let room = page_area::room(tab.content, state.ours.is_some(), inset);
        let ringed = focus == Focus::Page &&
            state.page_stops == 0 &&
            !matches!(
                tab.content,
                Content::Settings | Content::Bookmarks | Content::History
            );
        let mut page = page_area::page_area(paint, content, room, ringed);
        if let Some(screen) = state.downloads.as_ref().and_then(|bar| bar.panel.as_ref()) {
            // A click outside the panel closes it and does nothing else; the panel hangs below
            // the toolbar, at the right, under the button that opened it (rule DL6).
            page = page.push(
                mouse_area(container(Space::new()).width(Fill).height(Fill))
                    .on_press(Message::CloseDownloads),
            );
            page = page.push(page_area::hung(
                container(download_view::panel(
                    paint,
                    screen,
                    match focus {
                        Focus::Download(index) => Some(index),
                        _ => None,
                    },
                    Message::DownloadsPanelPressed,
                ))
                .padding(look::GAP)
                .align_right(Fill)
                .align_top(Fill),
                inset,
            ));
        }
        if let Some(panel) = &self.suggestions {
            // The panel hangs under the address field and does not stop the page (rules G3 and
            // BK11); a click on a line does what Enter would do with it.
            let icons: Vec<_> = panel
                .rows
                .iter()
                .map(|row| {
                    let place = self.tabs.place_of(row.tab?)?;
                    self.tabs.get(place)?.site_icon().cloned()
                })
                .collect();
            page = page.push(page_area::hung(
                container(suggest_view::panel(
                    paint,
                    panel,
                    &icons,
                    suggest_view::Place {
                        window_width: self.window_width,
                        scale,
                    },
                    Message::SuggestionPressed,
                    Message::Command(Command::GoToAddress),
                    Message::SuggestionsHeld,
                ))
                .align_top(Fill),
                inset,
            ));
        }
        if let Some(open) = &state.panel {
            // A click outside the panel closes it and is passed on to nothing (section 9.3); the
            // panel hangs below the toolbar, and the button that opened it stays in view.
            page = page.push(
                mouse_area(container(Space::new()).width(Fill).height(Fill))
                    .on_press(Message::ClosePanel),
            );
            page = page.push(page_area::hung(
                container(site_view::panel(
                    paint,
                    open,
                    scale,
                    focus,
                    Message::PanelPressed,
                ))
                .padding(iced::Padding {
                    left: page_area::under_the_button(self.window_width, look::SITE_PANEL_WIDTH),
                    ..iced::Padding::new(look::GAP)
                })
                .align_left(Fill)
                .align_top(Fill),
                inset,
            ));
        }
        // The refusal of an address that was typed stands under the address field, where the
        // person is looking; every other message stands at the lower left corner (issue #472,
        // W5).
        let at_field = state.status.is_some() &&
            tab.notice_is_refusal() &&
            tab.notice.as_ref() == state.status.as_ref();
        // In a low window the question hangs over the rows under the toolbar too, if there are
        // any, unless the menu is open or that refusal is shown, which the question must not
        // cover.
        let low = crate::toolbar::is_low(self.window_height) &&
            (state.line.is_some() || find_bar.is_some()) &&
            state.menu.is_none() &&
            !at_field;
        let mut over_rows = None;
        if let Some(question) = &state.question {
            // The question hangs from the site button, under the toolbar, and does not stop the
            // page: a click outside it reaches the page (rule PK9).
            let card = question_view::card(
                paint,
                question,
                scale,
                focus,
                Message::QuestionAnswer,
                crate::toolbar::rows_are_stacked(self.window_width),
                crate::toolbar::is_low(self.window_height),
                Message::QuestionScrolled,
            );
            let left = page_area::under_the_button(self.window_width, look::QUESTION_WIDTH);
            (page, over_rows) = page_area::question(page, card, left, low, inset);
        }
        if let Some(status) = state.status {
            let panel = container(text(status).size(look::SMALL_TEXT))
                .padding(look::PANEL_PADDING)
                .style(paint.panel())
                .id(widget::Id::new(STATUS_ID));
            let placed = if at_field {
                container(panel)
                    .padding(iced::Padding {
                        left: look::ADDRESS_FIELD_LEFT,
                        ..iced::Padding::new(look::GAP)
                    })
                    .align_left(Fill)
                    .align_top(Fill)
            } else {
                container(panel)
                    .padding(look::GAP)
                    .align_left(Fill)
                    .align_bottom(Fill)
            };
            page = page.push(page_area::hung(placed, inset));
        }
        if let Some(shown) = &state.notification {
            // The card that shows a notification stands over the lower right corner of the page,
            // and does not stop the page: a click outside it reaches the page.
            page = page.push(page_area::hung(
                container(notification_view::card(
                    paint,
                    shown,
                    focus == Focus::Notification,
                    Message::NotificationClose,
                ))
                .padding(look::GAP)
                .align_right(Fill)
                .align_bottom(Fill),
                inset,
            ));
        }
        if let Some(menu) = &state.menu {
            // The menu hangs from its button at the right, below the toolbar, over the page and
            // whatever hangs over that (rule MN12). A click outside it closes it and does nothing
            // else.
            page = page.push(
                mouse_area(container(Space::new()).width(Fill).height(Fill))
                    .on_press(Message::CloseMenu),
            );
            // What hangs over the page is in from the window's edge.
            let width =
                crate::menu::width(look::MENU_WIDTH, self.window_width, page_area::PAGE_INSET);
            page = page.push(page_area::hung(
                container(menu_view::menu(
                    paint,
                    menu,
                    match focus {
                        Focus::Menu(stop) => stop,
                        _ => None,
                    },
                    width,
                    self.pixel_scale(),
                    Message::MenuPressed,
                    Message::InMenu,
                ))
                .align_right(Fill)
                .align_top(Fill),
                inset,
            ));
        }
        let page = container(page)
            .id(widget::Id::new(PAGE_ID))
            .width(Fill)
            .height(Fill);

        // The band of the row. While the window draws its own title bar the three buttons stand
        // at its right end, and its empty part drags the window.
        let band = match self.chrome {
            Some(chrome) => {
                let buttons = title_bar_view::buttons(
                    paint,
                    &title_bar_view::Buttons {
                        maximised: chrome.maximised,
                        hover: chrome.hover,
                        keyboard: match focus {
                            Focus::Window(button) => Some(button),
                            _ => None,
                        },
                        scale: self.pixel_scale(),
                    },
                    |button| Message::Chrome(ChromeMessage::Press(button)),
                );
                let buttons = mouse_area(buttons)
                    .on_right_press(Message::Chrome(ChromeMessage::RightPressOnControl));
                Element::from(
                    row![
                        tab_row,
                        Space::new().width(look::WINDOW_BUTTONS_BEFORE),
                        buttons
                    ]
                    .align_y(iced::Center),
                )
            },
            None => tab_row.into(),
        };
        let strip = container(band)
            .padding([look::STRIP_PADDING, look::GAP])
            .width(Fill)
            .style(paint.strip());
        let strip: Element<'_, Message> = if self.chrome.is_some() {
            mouse_area(strip)
                .on_press(Message::Chrome(ChromeMessage::Drag))
                .on_double_click(Message::Chrome(ChromeMessage::ToggleMaximise))
                .on_right_press(Message::Chrome(ChromeMessage::Menu))
                .into()
        } else {
            strip.into()
        };
        let mut rows: Vec<Element<'_, Message>> = Vec::new();
        // The line has a row of its own between the toolbar and the page, so it covers nothing
        // (NM3). The keyboard is on one of its buttons only if it was put there.
        if let Some(shown) = &state.line {
            let line = watch(
                notice_view::line(
                    paint,
                    shown,
                    match focus {
                        Focus::Line(index) => Some(index),
                        _ => None,
                    },
                    Message::LinePressed,
                    crate::toolbar::rows_are_stacked(self.window_width),
                    self.pixel_scale(),
                ),
                close_menu.clone(),
            );
            rows.push(line.into());
            rows.push(bar_rule(paint));
        }
        // The find bar is the next row, under the line and over the page, and covers nothing
        // (rule FP2).
        if let Some(bar) = find_bar {
            rows.push(watch(bar, close_menu).into());
            rows.push(bar_rule(paint));
        }
        let below = page_area::under_toolbar(page_area::below(rows, page.into()), over_rows);
        let window: Element<'_, Message> = column![strip, toolbar, bar_rule(paint), below].into();
        let edge = self.window_edge();
        let window = if edge > 0.0 {
            container(window)
                .padding(edge)
                .style(paint.window_edge())
                .into()
        } else {
            window
        };
        let mut layers = Stack::new().push(window).width(Fill).height(Fill);
        if let Some(menu) = tab_menu {
            layers = layers.push(menu);
        }
        let window = self.with_edges(layers.into());
        match &self.smooth {
            Some(run) => crate::smooth_probe::probed(window, &run.drawn),
            None => window,
        }
    }

    /// The menu of a tab or of a group over the whole window, below the row and where its tab
    /// or label is. A click outside it closes it and does nothing else. The window is in a stack
    /// also while no menu is open, so that its widgets keep their state when one opens.
    fn tab_menu_layer<'a>(&self, state: &access::State) -> Option<Element<'a, Message>> {
        let at = match (&state.tab_menu, &state.group_menu) {
            (Some(menu), _) => Hit::Tab(self.tabs.place_of(menu.tab)?),
            (None, Some(menu)) => Hit::Label(menu.group),
            (None, None) => return None,
        };
        let edge = self.window_edge();
        let margin = look::GAP + edge;
        let width = crate::menu::width(look::MENU_WIDTH, self.window_width, margin);
        let left = self
            .strip_now()
            .items
            .iter()
            .find(|placed| match placed.entry {
                group_row::Entry::Tab { index, .. } => at == Hit::Tab(index),
                group_row::Entry::Label { group, .. } => at == Hit::Label(group),
            })
            .map_or(0.0, |placed| placed.x - self.tab_scroll);
        let left = crate::tab_menu_view::left(margin + left, width, self.window_width, margin);
        let below = edge + 2.0 * look::STRIP_PADDING + look::TAB_HEIGHT + 2.0 * look::RING_WIDTH;
        let outside = mouse_area(container(Space::new()).width(Fill).height(Fill))
            .on_press(Message::CloseTabMenu)
            .on_right_press(Message::CloseTabMenu);
        let menu = match (&state.tab_menu, &state.group_menu) {
            (Some(menu), _) => crate::tab_menu_view::menu(
                self.paint,
                menu,
                match state.focus {
                    Focus::TabMenu(stop) => stop,
                    _ => None,
                },
                width,
                Message::TabMenuPressed,
                Message::InMenu,
            ),
            (None, Some(menu)) => crate::group_menu_view::menu(
                self.paint,
                menu,
                match state.focus {
                    Focus::GroupMenu(stop) => stop,
                    _ => None,
                },
                width,
                self.pixel_scale(),
                crate::group_menu_view::Handlers {
                    press: Message::GroupMenuPressed,
                    named: Message::GroupNamed,
                    inside: Message::InMenu,
                },
            ),
            (None, None) => return None,
        };
        let card = container(menu).padding(iced::Padding {
            top: below,
            left,
            bottom: margin,
            right: 0.0,
        });
        Some(
            Stack::new()
                .push(outside)
                .push(card)
                .width(Fill)
                .height(Fill)
                .into(),
        )
    }
}

/// The thin line under the toolbar, and under each bar that stands below it.
fn bar_rule(paint: Paint) -> Element<'static, Message> {
    container(Space::new())
        .width(Fill)
        .height(look::EDGE_WIDTH)
        .style(paint.rule())
        .into()
}

/// The address field: what is in it, in its box, and the ring round the whole of it.
pub(super) fn address_box<'a>(
    paint: Paint,
    parts: impl Into<Element<'a, Message>>,
    focused: bool,
) -> iced::widget::Container<'a, Message> {
    let field = container(parts)
        .height(look::FIELD_HEIGHT)
        .width(Fill)
        .padding(look::EDGE_WIDTH)
        .style(paint.address_box(focused));
    // The ring of the whole field, when the keyboard is in its text.
    container(field)
        .width(Fill)
        .padding(look::RING_WIDTH)
        .style(paint.field_ring(focused))
}

/// The toolbar round its row.
pub(super) fn toolbar_box<'a>(row: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    container(row)
        .id(widget::Id::new(TOOLBAR_ID))
        .padding(look::TOOLBAR_PADDING)
        .width(Fill)
        .into()
}

/// A button of the toolbar that shows an icon for a command (Back, Forward and Reload): its
/// name in the accessibility tree and its tooltip are those of [`command_button`].
pub(super) fn icon_button(
    paint: Paint,
    command: Command,
    icon: Picture,
    enabled: bool,
    focused: bool,
) -> Element<'static, Message> {
    let face = button(center(icon))
        .width(look::TARGET)
        .height(look::TARGET)
        .padding(0)
        .style(paint.tool_button(look::BUTTON_RADIUS));
    with_hint(paint, command, command.hint(), face, enabled, focused)
}

/// The reload button while a page loads (NG1): the same button in the same place, with the
/// name "Stop". Its press is Reload's, which the window reads as a stop while there is a load.
fn stop_button(paint: Paint, focused: bool, scale: f32) -> Element<'static, Message> {
    let face = button(center(Picture::new(Icon::Stop, look::ICON_RELOAD, scale)))
        .width(look::TARGET)
        .height(look::TARGET)
        .padding(0)
        .style(paint.tool_button(look::BUTTON_RADIUS));
    with_hint(
        paint,
        Command::Reload,
        crate::strings::broken::LOAD_STOP.to_owned(),
        face,
        true,
        focused,
    )
}

/// A button that sends a command, with the command's label and key in its tooltip. The container
/// around it has the id that the accessibility tree finds the button's place by: Iced's button
/// passes none of its own on. A click sends [`Message::Pressed`], which also takes the keyboard
/// to the button.
pub(super) fn command_button(
    paint: Paint,
    command: Command,
    enabled: bool,
    focused: bool,
) -> Element<'static, Message> {
    let face = button(text(command.label()).size(look::TEXT))
        .height(look::TARGET)
        .padding([look::BUTTON_PADDING, look::BUTTON_SIDE]);
    let face = face.style(paint.button());
    with_hint(paint, command, command.hint(), face, enabled, focused)
}

fn with_hint(
    paint: Paint,
    command: Command,
    hint: String,
    face: iced::widget::Button<'static, Message>,
    enabled: bool,
    focused: bool,
) -> Element<'static, Message> {
    ring(
        paint,
        container(tooltip(
            face.on_press_maybe(enabled.then_some(Message::Pressed(command))),
            container(text(hint).size(look::SMALL_TEXT))
                .padding(look::GAP)
                .style(paint.panel()),
            tooltip::Position::Bottom,
        ))
        .id(widget::Id::new(command.name())),
        focused,
    )
    .into()
}

/// The ring of a text field, drawn whenever it has the keyboard.
pub(super) fn field_ring<'a>(
    paint: Paint,
    control: impl Into<Element<'a, Message>>,
    focused: bool,
) -> iced::widget::Container<'a, Message> {
    container(control)
        .padding(look::RING_WIDTH + look::RING_GAP)
        .style(paint.field_ring(focused))
}

/// Draws a ring round a control if the keyboard brought the keyboard's place there. The space
/// for the ring is always there (and is empty when the control does not have the keyboard), so
/// that nothing moves when the keyboard does.
pub(super) fn ring<'a>(
    paint: Paint,
    control: impl Into<Element<'a, Message>>,
    focused: bool,
) -> iced::widget::Container<'a, Message> {
    container(control)
        .padding(look::RING_WIDTH + look::RING_GAP)
        .style(paint.ring(focused))
}

#[cfg(test)]
mod tests {
    use iced::widget::Space;

    use super::*;
    use crate::look::{Colours, Scheme, System, Variant};
    use crate::paint::LIT;

    /// The ring of a button of the toolbar and of every other control of the window that is no
    /// text field (issue #730). The address field keeps its own.
    #[test]
    fn the_ring_of_a_control_is_for_the_keyboard_and_that_of_a_field_is_not() {
        let colours = Colours::new(Scheme::Fjord, Variant::Light, &System::default());
        for rings in [true, false] {
            let paint = Paint::new(colours).with_rings(rings);
            LIT.set(0);
            drop(ring(paint, Space::new(), true));
            assert_eq!(LIT.get(), usize::from(rings));
            LIT.set(0);
            drop(field_ring(paint, Space::new(), true));
            assert_eq!(LIT.get(), 1, "{rings}");
        }
    }
}
