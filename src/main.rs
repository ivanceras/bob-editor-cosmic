use std::collections::HashMap;

use cosmic::app::{Core, Settings, Task};
use cosmic::iced::mouse::{self, Cursor};
use cosmic::iced::widget::canvas::{self, Canvas, Event, Frame, Geometry, Path, Stroke};
use cosmic::iced::widget::pane_grid::{self, PaneGrid};
use cosmic::iced::widget::scrollable::{self, Scrollable};
use cosmic::iced::widget::text_editor;
use cosmic::iced::{Color, Length, Point, Radius, Rectangle, Size, Vector};
use cosmic::widget::canvas::{Event as CanvasEvent, LineCap, LineDash, LineJoin, Program};
use cosmic::widget::menu::{self, Item as MenuItem, Tree as MenuTree};
use cosmic::widget::RcElementWrapper;
use cosmic::widget::{self, button, column, container, row, text, text_input};
use cosmic::{Application, Element, Renderer, Theme};

fn main() -> cosmic::iced::Result {
    let settings = Settings::default().size(Size::new(1000.0, 750.0));
    cosmic::app::run::<DrawingApp>(settings, ())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tool {
    Circle,
    Rectangle,
    RoundedRect,
    CurvePath,
    QuadraticCurve,
}

// ============================================================================
// 1. Toolbar Icon Program (Draws Solid or Dashed Rectangle via Path Stroke)
// ============================================================================

struct ToolIcon {
    tool: Tool,
}

impl<Message> Program<Message, Theme, Renderer> for ToolIcon {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        theme: &Theme,
        bounds: Rectangle,
        _cursor: Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());

        let pad = 3.0;

        let color = Color::from(theme.cosmic().on_bg_color());

        let stroke = match self.tool {
            Tool::Circle => {
                let center = Point::new(bounds.width / 2.0, bounds.height / 2.0);
                let radius = (bounds.width.min(bounds.height) / 2.0) - 2.5;
                let stroke = Stroke::default().with_color(color).with_width(1.75);
                frame.stroke(&Path::circle(center, radius), stroke);
            }
            Tool::Rectangle => {
                let path = Path::rectangle(
                    Point::new(pad, pad),
                    Size::new(bounds.width - pad * 2.0, bounds.height - pad * 2.0),
                );
                let stroke = Stroke::default().with_color(color).with_width(1.75);
                frame.stroke(&path, stroke);
            }
            Tool::RoundedRect => {
                let path = Path::rounded_rectangle(
                    Point::new(pad, pad),
                    Size::new(bounds.width - pad * 2.0, bounds.height - pad * 2.0),
                    Radius::new(4.0),
                );
                let stroke = Stroke::default().with_color(color).with_width(1.75);
                frame.stroke(&path, stroke);
            }
            Tool::QuadraticCurve => {
                let path = Path::line(
                    Point::new(pad, pad),
                    Point::new(bounds.width - pad * 2.0, bounds.height - pad * 2.0),
                );
                let stroke = Stroke::default().with_color(color).with_width(1.75);
                frame.stroke(&path, stroke);
            }
            Tool::CurvePath => {
                let stroke = Stroke {
                    style: color.into(),
                    width: 1.75,
                    line_cap: LineCap::Butt,
                    line_join: LineJoin::Miter,
                    line_dash: LineDash {
                        segments: &[3.0, 2.0],
                        offset: 0,
                    },
                };
                let path = Path::rectangle(
                    Point::new(pad, pad),
                    Size::new(bounds.width - pad * 2.0, bounds.height - pad * 2.0),
                );
                frame.stroke(&path, stroke);
            }
        };

        vec![frame.into_geometry()]
    }
}

#[derive(Debug, Clone)]
enum Shape {
    Circle {
        center: Point,
        radius: f32,
    },
    Rectangle {
        top_left: Point,
        size: Size,
        is_round: bool,
    },
    QuadraticCurve {
        start: Point,
        control: Point,
        end: Point,
    },
    CurvePath {
        points: Vec<Point>,
    },
}

impl Shape {
    fn draw(&self, frame: &mut Frame, color: Color) {
        let stroke = Stroke::default().with_width(2.5).with_color(color);

        match self {
            Shape::Circle { center, radius } => {
                if *radius > 0.5 {
                    let circle = Path::circle(*center, *radius);
                    frame.stroke(&circle, stroke);
                }
            }
            Shape::Rectangle {
                top_left,
                size,
                is_round,
            } => {
                if size.width > 0.5 && size.height > 0.5 {
                    if *is_round {
                        let rect = Path::rounded_rectangle(*top_left, *size, Radius::new(10.0));
                        frame.stroke(&rect, stroke);
                    } else {
                        let rect = Path::rectangle(*top_left, *size);
                        frame.stroke(&rect, stroke);
                    }
                }
            }
            Shape::QuadraticCurve {
                start,
                control,
                end,
            } => {
                let rect = Path::rectangle(*start, (*end - *start).into());
                frame.stroke(&rect, stroke);
            }
            Shape::CurvePath { points } => {
                if points.len() >= 2 {
                    let path = Path::new(|builder| {
                        builder.move_to(points[0]);
                        for i in 1..points.len() - 1 {
                            let mid = Point::new(
                                (points[i].x + points[i + 1].x) / 2.0,
                                (points[i].y + points[i + 1].y) / 2.0,
                            );
                            builder.quadratic_curve_to(points[i], mid);
                        }
                        if let Some(&last) = points.last() {
                            builder.line_to(last);
                        }
                    });
                    frame.stroke(&path, stroke);
                }
            }
        }
    }
}

/// Actions triggered by the File, Edit, and View menus
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AppMenuAction {
    NewCanvas,
    Quit,
    Undo,
    Redo,
    Clear,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    ToggleGrid,
}

impl menu::action::MenuAction for AppMenuAction {
    type Message = Message;

    fn message(&self) -> Self::Message {
        match self {
            AppMenuAction::NewCanvas => Message::NewCanvas,
            AppMenuAction::Quit => Message::Quit,
            AppMenuAction::Undo => Message::Undo,
            AppMenuAction::Redo => Message::Redo,
            AppMenuAction::Clear => Message::Clear,
            AppMenuAction::ZoomIn => Message::ZoomIn,
            AppMenuAction::ZoomOut => Message::ZoomOut,
            AppMenuAction::ZoomReset => Message::ZoomReset,
            AppMenuAction::ToggleGrid => Message::ToggleGrid,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub enum PaneKind {
    Canvas,
    Editor,
}

#[derive(Debug, Clone)]
enum Message {
    SelectTool(Tool),
    AddShape(Shape),
    WidthInput(String),
    HeightInput(String),
    ApplyCanvasSize,
    NewCanvas,
    Quit,
    Undo,
    Redo,
    Clear,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    ToggleGrid,
    EditorAction(text_editor::Action),
    // PaneGrid resize message
    PaneResized(pane_grid::ResizeEvent),
}

struct DrawingApp {
    core: Core,
    active_tool: Tool,
    shapes: Vec<Shape>,
    redo_stack: Vec<Shape>,
    canvas_width: f32,
    canvas_height: f32,
    width_input: String,
    height_input: String,
    zoom: f32,
    show_grid: bool,
    cache: canvas::Cache,
    editor_content: text_editor::Content,
    // Side-by-side panes state
    panes: pane_grid::State<PaneKind>,
}

impl Application for DrawingApp {
    type Executor = cosmic::executor::Default;
    type Flags = ();
    type Message = Message;

    const APP_ID: &'static str = "com.example.CosmicDraw";

    fn core(&self) -> &Core {
        &self.core
    }

    fn core_mut(&mut self) -> &mut Core {
        &mut self.core
    }

    fn init(core: Core, _flags: Self::Flags) -> (Self, Task<Self::Message>) {
        // Initialize PaneGrid with Canvas on the left and Editor on the right
        let (mut panes, canvas_pane) = pane_grid::State::new(PaneKind::Canvas);
        let _editor_pane = panes.split(pane_grid::Axis::Vertical, canvas_pane, PaneKind::Editor);
        let default_w = 1200.0;
        let default_h = 900.0;

        let app = Self {
            core,
            active_tool: Tool::CurvePath,
            shapes: Vec::new(),
            redo_stack: Vec::new(),
            canvas_width: default_w,
            canvas_height: default_h,
            width_input: default_w.to_string(),
            height_input: default_h.to_string(),
            zoom: 1.0,
            show_grid: true,
            cache: canvas::Cache::default(),
            editor_content: text_editor::Content::with_text(
                "Welcome to COSMIC Sketch & Notes!\n\nDraw on the left, type your notes on the right.",
            ),
            panes,
        };

        (app, Task::none())
    }

    /// Places File, Edit, and View menus in the COSMIC window header bar
    fn header_start(&self) -> Vec<Element<'_, Self::Message>> {
        let key_binds = HashMap::new();

        let file_menu = MenuTree::with_children(
            RcElementWrapper::new(Element::from(menu::root("File"))),
            menu::items(
                &key_binds,
                vec![
                    MenuItem::Button("New Canvas", None, AppMenuAction::NewCanvas),
                    MenuItem::Divider,
                    MenuItem::Button("Quit", None, AppMenuAction::Quit),
                ],
            ),
        );

        let edit_menu = MenuTree::with_children(
            RcElementWrapper::new(Element::from(menu::root("Edit"))),
            menu::items(
                &key_binds,
                vec![
                    MenuItem::Button("Undo", None, AppMenuAction::Undo),
                    MenuItem::Button("Redo", None, AppMenuAction::Redo),
                    MenuItem::Divider,
                    MenuItem::Button("Clear Canvas", None, AppMenuAction::Clear),
                ],
            ),
        );

        let view_menu = MenuTree::with_children(
            RcElementWrapper::new(Element::from(menu::root("View"))),
            menu::items(
                &key_binds,
                vec![
                    MenuItem::Button("Zoom In", None, AppMenuAction::ZoomIn),
                    MenuItem::Button("Zoom Out", None, AppMenuAction::ZoomOut),
                    MenuItem::Button("Reset Zoom (100%)", None, AppMenuAction::ZoomReset),
                    MenuItem::Divider,
                    MenuItem::CheckBox(
                        "Show Grid",
                        None,
                        self.show_grid,
                        AppMenuAction::ToggleGrid,
                    ),
                ],
            ),
        );

        vec![menu::bar(vec![file_menu, edit_menu, view_menu]).into()]
    }

    fn update(&mut self, message: Self::Message) -> Task<Self::Message> {
        match message {
            Message::SelectTool(tool) => {
                self.active_tool = tool;
            }
            Message::AddShape(shape) => {
                self.shapes.push(shape);
                self.redo_stack.clear();
                self.cache.clear();
            }
            Message::WidthInput(val) => {
                self.width_input = val;
            }
            Message::HeightInput(val) => {
                self.height_input = val;
            }
            Message::ApplyCanvasSize => {
                if let Ok(w) = self.width_input.trim().parse::<f32>() {
                    self.canvas_width = w.clamp(100.0, 8192.0);
                }
                if let Ok(h) = self.height_input.trim().parse::<f32>() {
                    self.canvas_height = h.clamp(100.0, 8192.0);
                }
                self.width_input = self.canvas_width.to_string();
                self.height_input = self.canvas_height.to_string();
                self.cache.clear();
            }
            Message::NewCanvas => {
                self.shapes.clear();
                self.redo_stack.clear();
                self.canvas_width = 1200.0;
                self.canvas_height = 900.0;
                self.width_input = "1200".to_string();
                self.height_input = "900".to_string();
                self.zoom = 1.0;
                self.cache.clear();
            }
            Message::Quit => {
                std::process::exit(0);
            }
            Message::Undo => {
                if let Some(shape) = self.shapes.pop() {
                    self.redo_stack.push(shape);
                    self.cache.clear();
                }
            }
            Message::Redo => {
                if let Some(shape) = self.redo_stack.pop() {
                    self.shapes.push(shape);
                    self.cache.clear();
                }
            }
            Message::Clear => {
                self.shapes.clear();
                self.redo_stack.clear();
                self.cache.clear();
            }
            Message::ZoomIn => {
                self.zoom = (self.zoom + 0.25).min(4.0);
                self.cache.clear();
            }
            Message::ZoomOut => {
                self.zoom = (self.zoom - 0.25).max(0.25);
                self.cache.clear();
            }
            Message::ZoomReset => {
                self.zoom = 1.0;
                self.cache.clear();
            }
            Message::ToggleGrid => {
                self.show_grid = !self.show_grid;
                self.cache.clear();
            }
            Message::EditorAction(action) => {
                self.editor_content.perform(action);
                self.cache.clear();
            }
            Message::PaneResized(pane_grid::ResizeEvent { split, ratio }) => {
                self.panes.resize(split, ratio);
                self.cache.clear();
            }
        }
        Task::none()
    }

    fn view(&self) -> Element<'_, Self::Message> {
        let tool_btn = |label: &'static str, tool: Tool| {
            let icon = widget::canvas(ToolIcon { tool })
                .width(Length::Fixed(32.0))
                .height(Length::Fixed(32.0));

            let content = row::with_capacity(2)
                .push(icon)
                .push(text(label))
                .spacing(8)
                .align_y(cosmic::iced::Alignment::Center);

            let mut btn = button::custom(content)
                .on_press(Message::SelectTool(tool))
                .padding([6, 12]);

            if self.active_tool == tool {
                btn = btn.class(cosmic::theme::Button::Suggested);
            } else {
                btn = btn.class(cosmic::theme::Button::Standard);
            }
            btn
        };

        let toolbar = column::with_capacity(11)
            .spacing(8)
            .align_x(cosmic::iced::Alignment::Start)
            .push(tool_btn("Circle", Tool::Circle))
            .push(tool_btn("ArrowLine", Tool::QuadraticCurve))
            .push(tool_btn("Rectangle", Tool::Rectangle))
            .push(tool_btn("RoundedRect", Tool::RoundedRect))
            .push(tool_btn("Curve Path", Tool::CurvePath));

        // 2. Resizable PaneGrid (Drawing Canvas + Text Editor)
        let pane_grid = PaneGrid::new(&self.panes, |_id, pane_kind, _is_maximized| {
            let content: Element<'_, Message> = match pane_kind {
                PaneKind::Canvas => {
                    let drawing_canvas = Canvas::new(BoardProgram {
                        active_tool: self.active_tool,
                        shapes: &self.shapes,
                        zoom: self.zoom,
                        show_grid: self.show_grid,
                        cache: &self.cache,
                    })
                    .width(Length::Fixed(self.canvas_width * self.zoom))
                    .height(Length::Fixed(self.canvas_height * self.zoom));

                    Scrollable::new(drawing_canvas)
                        .direction(scrollable::Direction::Both {
                            vertical: scrollable::Scrollbar::default(),
                            horizontal: scrollable::Scrollbar::default(),
                        })
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .into()
                }

                PaneKind::Editor => {
                    // 3. Right-Side Text Editor
                    let editor = text_editor(&self.editor_content)
                        .on_action(Message::EditorAction)
                        .height(Length::Fill)
                        .padding(12);

                    container(editor)
                        .width(Length::FillPortion(1))
                        .height(Length::Fill)
                        .into()
                }
            };

            pane_grid::Content::new(content)
        })
        .width(Length::Fill)
        .height(Length::Fill)
        .spacing(4)
        .on_resize(10, Message::PaneResized);

        row![toolbar, widget::divider::vertical::default(), pane_grid,]
            .height(Length::Fill)
            .width(Length::Fill)
            .into()
    }
}
#[derive(Default)]
struct Interaction {
    drawing_shape: Option<Shape>,
    drag_start: Option<Point>,
}
struct BoardProgram<'a> {
    active_tool: Tool,
    shapes: &'a [Shape],
    zoom: f32,
    show_grid: bool,
    cache: &'a canvas::Cache,
}
impl<'a> canvas::Program<Message, Theme, Renderer> for BoardProgram<'a> {
    type State = Interaction;
    fn update(
        &self,
        state: &mut Self::State,
        event: &Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<canvas::Action<Message>> {
        let raw_pos = cursor.position_in(bounds)?;
        // Convert screen coordinates back to unscaled canvas space
        let cursor_pos = Point::new(raw_pos.x / self.zoom, raw_pos.y / self.zoom);
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                state.drag_start = Some(cursor_pos);
                state.drawing_shape = Some(match self.active_tool {
                    Tool::Circle => Shape::Circle {
                        center: cursor_pos,
                        radius: 0.0,
                    },
                    Tool::Rectangle => Shape::Rectangle {
                        top_left: cursor_pos,
                        size: Size::ZERO,
                        is_round: false,
                    },
                    Tool::RoundedRect => Shape::Rectangle {
                        top_left: cursor_pos,
                        size: Size::ZERO,
                        is_round: true,
                    },
                    Tool::QuadraticCurve => todo!(),
                    Tool::CurvePath => Shape::CurvePath {
                        points: vec![cursor_pos],
                    },
                });
                Some(canvas::Action::request_redraw().and_capture())
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                let start = state.drag_start?;
                let active = state.drawing_shape.as_mut()?;
                match active {
                    Shape::Circle { center, radius } => {
                        *center = start;
                        *radius = start.distance(cursor_pos);
                    }
                    Shape::Rectangle {
                        top_left,
                        size,
                        is_round,
                    } => {
                        top_left.x = start.x.min(cursor_pos.x);
                        top_left.y = start.y.min(cursor_pos.y);
                        size.width = (cursor_pos.x - start.x).abs();
                        size.height = (cursor_pos.y - start.y).abs();
                    }
                    Shape::QuadraticCurve{..} => todo!(),
                    Shape::CurvePath { points } => {
                        if points
                            .last()
                            .map_or(true, |last| last.distance(cursor_pos) > 2.0)
                        {
                            points.push(cursor_pos);
                        }
                    }
                }
                Some(canvas::Action::request_redraw().and_capture())
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                state.drag_start = None;
                if let Some(finished_shape) = state.drawing_shape.take() {
                    return Some(
                        canvas::Action::publish(Message::AddShape(finished_shape)).and_capture(),
                    );
                }
                None
            }
            _ => None,
        }
    }
    fn draw(
        &self,
        state: &Self::State,
        renderer: &Renderer,
        theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let cosmic = theme.cosmic();
        let shape_color = cosmic.on_bg_color().into();
        let in_progress_shape_color = cosmic.accent.base.into();
        let mut grid_color: Color = cosmic.palette.neutral_6.into();
        grid_color.a = grid_color.a * 0.2;

        let committed = self.cache.draw(renderer, bounds.size(), |frame| {
            let bg = Path::rectangle(Point::ORIGIN, bounds.size());

            let surface_bg: Color = cosmic.primary(true).base.into();
            frame.fill(&bg, surface_bg);

            frame.with_save(|frame| {
                frame.scale(self.zoom);
                if self.show_grid {
                    let grid_stroke = Stroke::default().with_width(1.0).with_color(grid_color);

                    let x_step = 10.0;
                    let y_step = 20.0;
                    let unscaled_w = bounds.width / self.zoom;
                    let unscaled_h = bounds.height / self.zoom;
                    let mut x = x_step;
                    while x < unscaled_w {
                        let line = Path::line(Point::new(x, 0.0), Point::new(x, unscaled_h));
                        frame.stroke(&line, grid_stroke);
                        x += x_step;
                    }
                    let mut y = y_step;
                    while y < unscaled_h {
                        let line = Path::line(Point::new(0.0, y), Point::new(unscaled_w, y));
                        frame.stroke(&line, grid_stroke);
                        y += y_step;
                    }
                }
                for shape in self.shapes {
                    shape.draw(frame, shape_color);
                }
            });
            frame.stroke(
                &bg,
                Stroke::default().with_width(1.0).with_color(grid_color),
            );
        });
        let mut preview_frame = Frame::new(renderer, bounds.size());
        if let Some(in_progress) = &state.drawing_shape {
            preview_frame.with_save(|frame| {
                frame.scale(self.zoom);
                in_progress.draw(frame, in_progress_shape_color);
            });
        }
        vec![committed, preview_frame.into_geometry()]
    }
    fn mouse_interaction(
        &self,
        _state: &Self::State,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        if cursor.is_over(bounds) {
            mouse::Interaction::Crosshair
        } else {
            mouse::Interaction::default()
        }
    }
}
