//#![deny(warnings)]

use cosmic::app::{Core, Settings, Task};
use cosmic::iced::keyboard::{self, Key};
use cosmic::iced::mouse::{self, Cursor};
use cosmic::iced::widget::canvas::{self, Action, Canvas, Event, Frame, Geometry, Path, Stroke};
use cosmic::iced::widget::pane_grid::{self, PaneGrid};
use cosmic::iced::widget::scrollable::{self, Scrollable};
use cosmic::iced::widget::text::Wrapping;
use cosmic::iced::widget::text_editor;
use cosmic::iced::{
    Alignment, Background, Border, Color, Font, Length, Point, Radius, Rectangle, Size, Vector,
};
use cosmic::widget::about::{about, About};
use cosmic::widget::canvas::{LineCap, LineJoin, Program};
use cosmic::widget::menu::{self, Item as MenuItem, Tree as MenuTree};
use cosmic::widget::RcElementWrapper;
use cosmic::widget::{self, button, column, container, context_drawer, row, text, tooltip};
use cosmic::ApplicationExt;
use cosmic::{Application, Element, Renderer, Theme};
use cosmic::app::ContextDrawer;
use std::collections::HashMap;
use std::path::PathBuf;

use line::Line;

mod file_dialog;
mod line;

fn main() -> cosmic::iced::Result {
    let settings = Settings::default().size(Size::new(1000.0, 750.0));
    cosmic::app::run::<DrawingApp>(settings, ())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Select,
    Circle,
    Rectangle,
    RoundedRect,
    ArrowLine,
    MultiPointCurve,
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

        match self.tool {
            Tool::Select => {
                // Normalize to a 24x24 grid
                let sx = bounds.width / 24.0;
                let sy = bounds.height / 24.0;
                let pt = |x: f32, y: f32| Point::new(x * sx, y * sy);

                // Classic Linux X11 / Wayland left_ptr silhouette
                let pointer = Path::new(|builder| {
                    builder.move_to(pt(6.0, 2.5)); // Sharp top-left tip
                    builder.line_to(pt(6.0, 18.5)); // Vertical left spine
                    builder.line_to(pt(9.8, 14.8)); // Left inner notch
                    builder.line_to(pt(13.2, 21.2)); // Angled tail bottom-left
                    builder.line_to(pt(15.6, 20.0)); // Angled tail bottom-right
                    builder.line_to(pt(12.2, 13.6)); // Right inner notch
                    builder.line_to(pt(18.2, 13.6)); // Horizontal right wing
                    builder.close();
                });

                // Subtle drop shadow for depth (characteristic of Adwaita/Breeze cursors)
                let shadow = Path::new(|builder| {
                    builder.move_to(pt(6.8, 3.5));
                    builder.line_to(pt(6.8, 19.5));
                    builder.line_to(pt(10.6, 15.8));
                    builder.line_to(pt(14.0, 22.2));
                    builder.line_to(pt(16.4, 21.0));
                    builder.line_to(pt(13.0, 14.6));
                    builder.line_to(pt(19.0, 14.6));
                    builder.close();
                });

                frame.fill(&shadow, Color::from_rgba(0.0, 0.0, 0.0, 0.25));

                // White outer border drawn first so the black fill sits crisply inside it
                frame.stroke(
                    &pointer,
                    Stroke::default()
                        .with_width(2.4)
                        .with_color(Color::WHITE)
                        .with_line_join(LineJoin::Round)
                        .with_line_cap(LineCap::Round),
                );

                // Classic Linux dark/black cursor body
                frame.fill(&pointer, Color::from_rgb(0.11, 0.11, 0.12));
            }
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
            Tool::ArrowLine => {
                let color: Color = theme.cosmic().on_bg_color().into();
                let scale = bounds.width.min(bounds.height) / 24.0;

                let line = Line::new(
                    Point::new(5.5 * scale, 5.5 * scale),
                    Point::new(19.0 * scale, 19.0 * scale),
                );

                line.draw_connector_line(
                    &mut frame,
                    color,
                    2.2 * scale, // stroke_width
                    2.5 * scale, // dot_radius
                    6.0 * scale, // arrow_length
                );
            }
            Tool::MultiPointCurve => {
                let sx = bounds.width / 24.0;
                let sy = bounds.height / 24.0;
                let pt = |x: f32, y: f32| Point::new(x * sx, y * sy);
                let color: Color = theme.cosmic().on_bg_color().into();

                // Smooth multi-segment S-curve passing through 3 anchor points
                let curve = Path::new(|builder| {
                    builder.move_to(pt(4.5, 18.5)); // Start point (bottom-left)
                                                    // First curve segment to middle inflection point (12.0, 12.0)
                    builder.bezier_curve_to(
                        pt(4.5, 11.5),  // Control 1
                        pt(9.5, 14.5),  // Control 2
                        pt(12.0, 12.0), // Midpoint node
                    );
                    // Second curve segment to end point (top-right)
                    builder.bezier_curve_to(
                        pt(14.5, 9.5),  // Control 3
                        pt(19.5, 12.5), // Control 4
                        pt(19.5, 5.5),  // End point (top-right)
                    );
                });

                frame.stroke(
                    &curve,
                    Stroke::default()
                        .with_width(2.0)
                        .with_color(color)
                        .with_line_cap(LineCap::Round)
                        .with_line_join(LineJoin::Round),
                );

                // Solid circular nodes at the 3 curve vertices
                let nodes = Path::new(|builder| {
                    let r = 2.1 * sx.min(sy);
                    builder.circle(pt(4.5, 18.5), r); // Start node
                    builder.circle(pt(12.0, 12.0), r); // Middle node
                    builder.circle(pt(19.5, 5.5), r); // End node
                });

                frame.fill(&nodes, color);
            }
        }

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
    ArrowLine {
        start: Point,
        control: Point,
        end: Point,
    },
    MultiPointCurve {
        points: Vec<Point>,
    },
}

impl Shape {
    fn draw(&self, frame: &mut Frame, stroke: Stroke) {
        match self {
            Shape::Circle { center, radius } => {
                frame.stroke(&Path::circle(*center, *radius), stroke);
            }
            Shape::Rectangle {
                top_left,
                size,
                is_round,
            } => {
                if *is_round {
                    frame.stroke(
                        &Path::rounded_rectangle(*top_left, *size, Radius::new(10.0)),
                        stroke,
                    );
                } else {
                    frame.stroke(&Path::rectangle(*top_left, *size), stroke);
                }
            }
            Shape::ArrowLine {
                start,
                control,
                end,
            } => {
                let path = Path::new(|builder| {
                    builder.move_to(*start);
                    builder.quadratic_curve_to(*control, *end);
                });
                frame.stroke(&path, stroke);
            }
            Shape::MultiPointCurve { points } => {
                if points.len() < 2 {
                    return;
                }
                let path = Path::new(|builder| {
                    builder.move_to(points[0]);
                    if points.len() == 2 {
                        builder.line_to(points[1]);
                    } else {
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
                    }
                });
                frame.stroke(&path, stroke);
            }
        }
    }

    /// Returns draggable handle positions for the shape
    fn handles(&self) -> Vec<Point> {
        match self {
            Shape::Circle { center, radius } => {
                vec![
                    *center,                                 // 0: Center (move)
                    Point::new(center.x, center.y - radius), // 1: Top
                    Point::new(center.x + radius, center.y), // 2: Right
                    Point::new(center.x, center.y + radius), // 3: Bottom
                    Point::new(center.x - radius, center.y), // 4: Left
                ]
            }
            Shape::Rectangle {
                top_left,
                size,
                is_round: _,
            } => {
                let left = top_left.x;
                let top = top_left.y;
                let right = left + size.width;
                let bottom = top + size.height;
                vec![
                    Point::new(left, top),     // 0: Top-Left
                    Point::new(right, top),    // 1: Top-Right
                    Point::new(right, bottom), // 2: Bottom-Right
                    Point::new(left, bottom),  // 3: Bottom-Left
                ]
            }
            Shape::ArrowLine {
                start,
                control,
                end,
            } => vec![*start, *control, *end],
            Shape::MultiPointCurve { points } => points.clone(),
        }
    }

    /// Updates a specific handle position by index
    fn move_handle(&mut self, handle_idx: usize, new_pos: Point) {
        match self {
            Shape::Circle { center, radius } => {
                if handle_idx == 0 {
                    *center = new_pos;
                } else if (1..=4).contains(&handle_idx) {
                    *radius = center.distance(new_pos).max(4.0);
                }
            }
            Shape::Rectangle {
                top_left,
                size,
                is_round: _,
            } => {
                let left = top_left.x;
                let top = top_left.y;
                let right = left + size.width;
                let bottom = top + size.height;

                // Anchor the corner opposite to the dragged handle
                let anchor = match handle_idx {
                    0 => Point::new(right, bottom), // Dragging Top-Left -> anchor Bottom-Right
                    1 => Point::new(left, bottom),  // Dragging Top-Right -> anchor Bottom-Left
                    2 => Point::new(left, top),     // Dragging Bottom-Right -> anchor Top-Left
                    3 => Point::new(right, top),    // Dragging Bottom-Left -> anchor Top-Right
                    _ => return,
                };

                *top_left = Point::new(anchor.x.min(new_pos.x), anchor.y.min(new_pos.y));
                *size = Size::new(
                    (anchor.x - new_pos.x).abs().max(4.0),
                    (anchor.y - new_pos.y).abs().max(4.0),
                );
            }
            Shape::ArrowLine {
                start,
                control,
                end,
            } => match handle_idx {
                0 => *start = new_pos,
                1 => *control = new_pos,
                2 => *end = new_pos,
                _ => {}
            },
            Shape::MultiPointCurve { points } => {
                if let Some(pt) = points.get_mut(handle_idx) {
                    *pt = new_pos;
                }
            }
        }
    }

    /// Translates the entire shape by delta
    fn translate(&mut self, delta: Vector) {
        match self {
            Shape::Circle { center, .. } => {
                *center = *center + delta;
            }
            Shape::Rectangle { top_left, .. } => {
                *top_left = *top_left + delta;
            }
            Shape::ArrowLine {
                start,
                control,
                end,
            } => {
                *start = *start + delta;
                *control = *control + delta;
                *end = *end + delta;
            }
            Shape::MultiPointCurve { points } => {
                for pt in points {
                    *pt = *pt + delta;
                }
            }
        }
    }

    /// Hit-testing within a pixel tolerance
    fn hit_test(&self, p: Point, tolerance: f32) -> bool {
        match self {
            Shape::Circle { center, radius } => {
                (center.distance(p) - *radius).abs() <= tolerance || center.distance(p) <= tolerance
            }
            Shape::Rectangle {
                top_left,
                size,
                is_round: _,
            } => {
                let r = *top_left;
                let right = r.x + size.width;
                let bottom = r.y + size.height;

                let near_horiz = (p.x >= r.x - tolerance && p.x <= right + tolerance)
                    && ((p.y - r.y).abs() <= tolerance || (p.y - bottom).abs() <= tolerance);
                let near_vert = (p.y >= r.y - tolerance && p.y <= bottom + tolerance)
                    && ((p.x - r.x).abs() <= tolerance || (p.x - right).abs() <= tolerance);

                near_horiz || near_vert
            }
            Shape::ArrowLine {
                start,
                control,
                end,
            } => hit_test_quadratic(*start, *control, *end, p, tolerance),
            Shape::MultiPointCurve { points } => {
                if points.len() < 2 {
                    return false;
                }
                if points.len() == 2 {
                    return dist_to_segment(p, points[0], points[1]) <= tolerance;
                }

                let mut start = points[0];
                for i in 1..points.len() - 1 {
                    let mid = Point::new(
                        (points[i].x + points[i + 1].x) / 2.0,
                        (points[i].y + points[i + 1].y) / 2.0,
                    );
                    if hit_test_quadratic(start, points[i], mid, p, tolerance) {
                        return true;
                    }
                    start = mid;
                }
                if let Some(&last) = points.last() {
                    if dist_to_segment(p, start, last) <= tolerance {
                        return true;
                    }
                }
                false
            }
        }
    }
}

/// Actions triggered by the File, Edit, and View menus
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MenuAction {
    NewCanvas,
    Quit,
    Undo,
    Redo,
    Clear,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    ToggleWordWrap,
    ToggleEditor,
    ToggleCanvas,
    NewFile,
    OpenFile,
    SaveFile,
    SaveFileAs,
    ExportFile,
    ToggleAbout,
}

impl menu::action::MenuAction for MenuAction {
    type Message = Message;

    fn message(&self) -> Self::Message {
        match self {
            MenuAction::NewCanvas => Message::NewCanvas,
            MenuAction::Quit => Message::Quit,
            MenuAction::Undo => Message::Undo,
            MenuAction::Redo => Message::Redo,
            MenuAction::Clear => Message::Clear,
            MenuAction::ZoomIn => Message::ZoomIn,
            MenuAction::ZoomOut => Message::ZoomOut,
            MenuAction::ZoomReset => Message::ZoomReset,
            MenuAction::ToggleWordWrap => Message::ToggleWordWrap,
            MenuAction::ToggleEditor => Message::ToggleEditor,
            MenuAction::ToggleCanvas => Message::ToggleCanvas,
            MenuAction::NewFile => Message::NewFile,
            MenuAction::OpenFile => Message::OpenFile,
            MenuAction::SaveFile => Message::SaveFile,
            MenuAction::SaveFileAs => Message::SaveFileAs,
            MenuAction::ExportFile => Message::ExportFile,
            MenuAction::ToggleAbout => Message::ToggleAbout,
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
    SelectShape(Option<usize>),
    UpdateShape(usize, Shape),
    AddShape(Shape),
    DeleteSelected,
    ClearCanvas,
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
    ToggleWordWrap,
    EditorAction(text_editor::Action),
    // PaneGrid resize message
    PaneResized(pane_grid::ResizeEvent),
    ToggleCanvas,
    ToggleEditor,
    NewFile,
    OpenFile,
    FileOpened(Result<(PathBuf, String), String>),
    SaveFile,
    SaveFileAs,
    ExportFile,
    FileSaved(Result<PathBuf, String>),
    FileExported(Result<PathBuf, String>),
    ToggleAbout,
    Open(String),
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
    word_wrap: bool,
    cache: canvas::Cache,
    editor_content: text_editor::Content,
    // Side-by-side panes state
    panes: pane_grid::State<PaneKind>,
    selected_shape: Option<usize>,
    canvas_pane: Option<pane_grid::Pane>,
    editor_pane: Option<pane_grid::Pane>,
    current_path: Option<PathBuf>,
    is_dirty: bool,
    status: String,
    about: About,
}

impl Application for DrawingApp {
    type Executor = cosmic::executor::Default;
    type Flags = ();
    type Message = Message;

    const APP_ID: &'static str = "com.ivanceras.BobEditor";

    fn core(&self) -> &Core {
        &self.core
    }

    fn core_mut(&mut self) -> &mut Core {
        &mut self.core
    }

    fn init(core: Core, _flags: Self::Flags) -> (Self, Task<Self::Message>) {
        let about = About::default()
            .name("About BobEditor")
            .icon(widget::icon::from_name(Self::APP_ID))
            .version("0.1.0")
            .author("Jovansonlee Cesar")
            .license("MPL-2.0")
            .license_url("https://choosealicense.com/licenses/mpl-2.0/")
            .developers([("Jovansonlee Cesar", "ivanceras@gmail.com")])
            .links([
                ("Website", "https://ivanceras.github.io/content/Svgbob.html"),
                ("Repository", "https://github.com/ivanceras/svgbob/"),
                ("Support", "https://github.com/ivanceras/svgbob/issues"),
            ]);

        // Initialize PaneGrid with Canvas on the left and Editor on the right
        let (mut panes, canvas_pane) = pane_grid::State::new(PaneKind::Canvas);
        let editor_pane = panes
            .split(pane_grid::Axis::Vertical, canvas_pane, PaneKind::Editor)
            .map(|(pane, _split)| pane);

        let default_w = 1200.0;
        let default_h = 900.0;

        let app = Self {
            core,
            active_tool: Tool::Circle,
            shapes: Vec::new(),
            redo_stack: Vec::new(),
            canvas_width: default_w,
            canvas_height: default_h,
            width_input: default_w.to_string(),
            height_input: default_h.to_string(),
            zoom: 1.0,
            word_wrap: true,
            cache: canvas::Cache::default(),
            editor_content: text_editor::Content::with_text(
                "Welcome to COSMIC Sketch & Notes!\n\nDraw on the left, type your notes on the right.",
            ),
            panes,
            selected_shape: None,
            canvas_pane: Some(canvas_pane),
            editor_pane,
            current_path: None,
            is_dirty: false,
            status: String::from("New document"),
            about,
        };

        (app, Task::none())
    }

    fn context_drawer(&self) -> ContextDrawer<'_, Self::Message> {
        let about = about(&self.about, |url| Message::Open(url.to_owned()));
        context_drawer(about, Message::ToggleAbout)
    }

    /// Places File, Edit, and View menus in the COSMIC window header bar
    fn header_start(&self) -> Vec<Element<'_, Self::Message>> {
        let key_binds = HashMap::new();

        let file_menu = MenuTree::with_children(
            RcElementWrapper::new(Element::from(menu::root("File"))),
            menu::items(
                &key_binds,
                vec![
                    MenuItem::Button("New Canvas", None, MenuAction::NewCanvas),
                    MenuItem::Button("New", None, MenuAction::NewFile),
                    MenuItem::Button("Open", None, MenuAction::OpenFile),
                    MenuItem::Button("Save", None, MenuAction::SaveFile),
                    MenuItem::Button("Save As", None, MenuAction::SaveFileAs),
                    MenuItem::Button("Export", None, MenuAction::ExportFile),
                    MenuItem::Divider,
                    MenuItem::Button("Quit", None, MenuAction::Quit),
                ],
            ),
        );

        let edit_menu = MenuTree::with_children(
            RcElementWrapper::new(Element::from(menu::root("Edit"))),
            menu::items(
                &key_binds,
                vec![
                    MenuItem::Button("Undo", None, MenuAction::Undo),
                    MenuItem::Button("Redo", None, MenuAction::Redo),
                    MenuItem::Divider,
                    MenuItem::Button("Clear Canvas", None, MenuAction::Clear),
                ],
            ),
        );

        let view_menu = MenuTree::with_children(
            RcElementWrapper::new(Element::from(menu::root("View"))),
            menu::items(
                &key_binds,
                vec![
                    MenuItem::Button("Zoom In", None, MenuAction::ZoomIn),
                    MenuItem::Button("Zoom Out", None, MenuAction::ZoomOut),
                    MenuItem::Button("Reset Zoom (100%)", None, MenuAction::ZoomReset),
                    MenuItem::Divider,
                    MenuItem::CheckBox(
                        "Editor",
                        None,
                        self.editor_pane.is_some(),
                        MenuAction::ToggleEditor,
                    ),
                    MenuItem::CheckBox(
                        "Canvas",
                        None,
                        self.canvas_pane.is_some(),
                        MenuAction::ToggleCanvas,
                    ),
                    MenuItem::CheckBox(
                        "Word Wrap",
                        None,
                        self.word_wrap,
                        MenuAction::ToggleWordWrap,
                    ),
                    MenuItem::Button("About", None, MenuAction::ToggleAbout),
                ],
            ),
        );

        vec![menu::bar(vec![file_menu, edit_menu, view_menu]).into()]
    }

    fn update(&mut self, message: Self::Message) -> Task<Self::Message> {
        match message {
            Message::SelectTool(tool) => {
                self.active_tool = tool;
                if tool != Tool::Select {
                    self.selected_shape = None;
                }
            }
            Message::SelectShape(idx) => {
                self.selected_shape = idx;
            }
            Message::UpdateShape(idx, shape) => {
                if let Some(target) = self.shapes.get_mut(idx) {
                    *target = shape;
                    self.cache.clear();
                }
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
            Message::DeleteSelected => {
                if let Some(idx) = self.selected_shape.take() {
                    if idx < self.shapes.len() {
                        self.shapes.remove(idx);
                        self.cache.clear();
                    }
                }
            }
            Message::ClearCanvas => {
                self.shapes.clear();
                self.selected_shape = None;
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
            Message::ToggleWordWrap => {
                self.word_wrap = !self.word_wrap;
                self.cache.clear();
            }
            Message::EditorAction(action) => {
                let is_edit = action.is_edit();
                self.editor_content.perform(action);
                if is_edit {
                    self.is_dirty = true;
                }
                self.cache.clear();
            }
            Message::PaneResized(pane_grid::ResizeEvent { split, ratio }) => {
                self.panes.resize(split, ratio);
                self.cache.clear();
            }
            Message::ToggleCanvas => {
                if let Some(canvas_pane) = self.canvas_pane {
                    // Only close if the editor is open, or reset to empty state
                    if self.editor_pane.is_some() {
                        self.panes.close(canvas_pane);
                        self.canvas_pane = None;
                    } else {
                        // Both are now hidden
                        self.canvas_pane = None;
                    }
                } else if let Some(editor_pane) = self.editor_pane {
                    // Editor is currently alone: split it, then swap so Canvas stays on the left
                    if let Some((new_canvas_pane, _split)) =
                        self.panes
                            .split(pane_grid::Axis::Vertical, editor_pane, PaneKind::Canvas)
                    {
                        self.panes.swap(editor_pane, new_canvas_pane);
                        self.canvas_pane = Some(new_canvas_pane);
                    }
                } else {
                    // Both were hidden: initialize a fresh PaneGrid with just the Canvas
                    let (panes, canvas_pane) = pane_grid::State::new(PaneKind::Canvas);
                    self.panes = panes;
                    self.canvas_pane = Some(canvas_pane);
                }
                self.cache.clear();
            }
            Message::ToggleEditor => {
                if let Some(editor_pane) = self.editor_pane {
                    if self.canvas_pane.is_some() {
                        self.panes.close(editor_pane);
                    }
                    self.editor_pane = None;
                } else if let Some(canvas_pane) = self.canvas_pane {
                    // Canvas is open: split vertically so Editor appears on the right
                    self.editor_pane = self
                        .panes
                        .split(pane_grid::Axis::Vertical, canvas_pane, PaneKind::Editor)
                        .map(|(pane, _split)| pane);
                } else {
                    // Both were hidden: initialize a fresh PaneGrid with just the Editor
                    let (panes, editor_pane) = pane_grid::State::new(PaneKind::Editor);
                    self.panes = panes;
                    self.editor_pane = Some(editor_pane);
                }
                self.cache.clear();
            }
            Message::NewFile => {
                self.editor_content = text_editor::Content::new();
                self.current_path = None;
                self.is_dirty = false;
                self.status = String::from("Created new file");
            }

            Message::OpenFile => {
                return Task::perform(file_dialog::open_file_dialog(), |res| {
                    cosmic::action::app(Message::FileOpened(res))
                });
            }

            Message::FileOpened(Ok((path, text))) => {
                self.editor_content = text_editor::Content::with_text(&text);
                self.status = format!("Opened: {}", path.display());
                self.current_path = Some(path);
                self.is_dirty = false;
            }

            Message::FileOpened(Err(err)) => {
                self.status = err;
            }

            Message::SaveFile => {
                let text = self.editor_content.text();
                if let Some(path) = self.current_path.clone() {
                    return Task::perform(file_dialog::write_file(path, text), |res| {
                        cosmic::action::app(Message::FileSaved(res))
                    });
                } else {
                    return Task::perform(
                        file_dialog::save_file_dialog(text, "Save File", "untitled.txt"),
                        |res| cosmic::action::app(Message::FileSaved(res)),
                    );
                }
            }

            Message::SaveFileAs => {
                let text = self.editor_content.text();
                let default_name = self
                    .current_path
                    .as_ref()
                    .and_then(|p| p.file_name())
                    .and_then(|n| n.to_str())
                    .unwrap_or("untitled.txt")
                    .to_string();

                return Task::perform(
                    file_dialog::save_file_dialog(text, "Save File As", default_name),
                    |res| cosmic::action::app(Message::FileSaved(res)),
                );
            }

            Message::ExportFile => {
                let text = self.editor_content.text();
                return Task::perform(file_dialog::export_file_dialog(text), |res| {
                    cosmic::action::app(Message::FileExported(res))
                });
            }

            Message::FileSaved(Ok(path)) => {
                self.status = format!("Saved: {}", path.display());
                self.current_path = Some(path);
                self.is_dirty = false;
            }

            Message::FileSaved(Err(err)) => {
                self.status = err;
            }

            Message::FileExported(Ok(path)) => {
                // Exporting writes a copy without changing `current_path` or `is_dirty`
                self.status = format!("Exported to: {}", path.display());
            }

            Message::FileExported(Err(err)) => {
                self.status = err;
            }
            Message::ToggleAbout => {
                self.toggle_show_context();
            }
            Message::Open(url) => match open::that_detached(url) {
                Ok(_) => (),
                Err(err) => eprintln!("Failed to open URL: {err}"),
            },
        }
        Task::none()
    }

    fn view(&self) -> Element<'_, Self::Message> {
        if self.canvas_pane.is_none() && self.editor_pane.is_none() {
            return container(text::body(
                "Both panes are hidden. Use the View menu to show the Canvas or Text Editor.",
            ))
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(cosmic::iced::Alignment::Center)
            .align_y(cosmic::iced::Alignment::Center)
            .into();
        }

        let tool_btn = |label: &'static str, tool: Tool| {
            let icon = widget::canvas(ToolIcon { tool })
                .width(Length::Fixed(32.0))
                .height(Length::Fixed(32.0));

            let content = row::with_capacity(2)
                .push(icon)
                .spacing(8)
                .align_y(cosmic::iced::Alignment::Center);

            let mut btn = button::custom(content)
                .on_press(Message::SelectTool(tool))
                .name(label)
                .padding([6, 12]);

            if self.active_tool == tool {
                btn = btn.class(cosmic::theme::Button::Suggested);
            } else {
                btn = btn.class(cosmic::theme::Button::Standard);
            }

            let btn_with_tooltip = tooltip(btn, text(label), tooltip::Position::Right);

            container(btn_with_tooltip)
                .width(Length::Shrink)
                .height(Length::Shrink)
                .align_x(Alignment::Start)
                .align_y(Alignment::Start)
        };

        // 2. Resizable PaneGrid (Drawing Canvas + Text Editor)
        let pane_grid = PaneGrid::new(&self.panes, |_id, pane_kind, _is_maximized| {
            let content: Element<'_, Message> = match pane_kind {
                PaneKind::Canvas => {
                    let toolbar = column![
                        tool_btn("Select", Tool::Select),
                        tool_btn("Circle", Tool::Circle),
                        tool_btn("ArrowLine", Tool::ArrowLine),
                        tool_btn("Rectangle", Tool::Rectangle),
                        tool_btn("RoundedRect", Tool::RoundedRect),
                        tool_btn("MultiPointCurve", Tool::MultiPointCurve),
                    ]
                    .spacing(8)
                    .padding([6, 12]);

                    let drawing_canvas = Canvas::new(self)
                        .width(Length::Fixed(self.canvas_width * self.zoom))
                        .height(Length::Fixed(self.canvas_height * self.zoom));

                    let scrolled_canvas = Scrollable::new(drawing_canvas)
                        .direction(scrollable::Direction::Both {
                            vertical: scrollable::Scrollbar::default(),
                            horizontal: scrollable::Scrollbar::default(),
                        })
                        .width(Length::Fill)
                        .height(Length::Fill);

                    row![
                        toolbar,
                        widget::divider::vertical::default(),
                        scrolled_canvas
                    ]
                    .height(Length::Fill)
                    .width(Length::Fill)
                    .into()
                }

                PaneKind::Editor => {
                    let wrapping = if self.word_wrap {
                        Wrapping::Word
                    } else {
                        Wrapping::None
                    };
                    // 3. Right-Side Text Editor
                    let editor = text_editor(&self.editor_content)
                        .on_action(Message::EditorAction)
                        .height(Length::Fill)
                        .padding(2)
                        .wrapping(wrapping)
                        .font(Font::MONOSPACE)
                        .style(|theme: &Theme, status: text_editor::Status| {
                            let cosmic = theme.cosmic();
                            let mut style = text_editor::Style {
                                background: Background::Color(Color::TRANSPARENT),
                                border: Border {
                                    color: cosmic.accent_color().into(),
                                    width: 2.0,
                                    radius: cosmic.radius_s().into(),
                                },
                                placeholder: cosmic.background(true).on.into(),
                                value: cosmic.background(true).on.into(),
                                selection: cosmic.accent_color().into(),
                            };

                            if matches!(status, text_editor::Status::Disabled) {
                                style.placeholder = Color {
                                    a: 0.4,
                                    ..style.placeholder
                                };
                            }

                            style
                        });

                    //Scrollable::new(editor)
                    //    .direction(scrollable::Direction::Both {
                    //        vertical: scrollable::Scrollbar::default(),
                    //        horizontal: scrollable::Scrollbar::default(),
                    //    })
                    //    .width(Length::Fill)
                    //    .height(Length::Fill)
                    //    .into()

                    container(editor)
                        .width(Length::Fill)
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

        pane_grid.into()
    }
}

#[derive(Debug, Clone)]
pub enum EditDrag {
    Handle {
        shape_idx: usize,
        handle_idx: usize,
    },
    MoveShape {
        shape_idx: usize,
        last_cursor: Point,
    },
}

#[derive(Debug, Default)]
pub enum InteractionState {
    #[default]
    Idle,
    DraggingShape {
        start: Point,
        current: Point,
    },
    ArrowLineStep1 {
        start: Point,
        end: Point,
    },
    ArrowLineStep2 {
        start: Point,
        end: Point,
        control: Point,
    },
    MultiPoint {
        points: Vec<Point>,
        cursor: Point,
    },
    Editing(EditDrag),
}

impl canvas::Program<Message, Theme, Renderer> for DrawingApp {
    type State = InteractionState;
    fn update(
        &self,
        state: &mut Self::State,
        event: &Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<Action<Message>> {
        // Keyboard shortcuts: Enter finishes multi-point curve; Delete/Backspace removes selected shape
        if let Event::Keyboard(keyboard::Event::KeyPressed { key, .. }) = event {
            if matches!(key, Key::Named(keyboard::key::Named::Enter)) {
                if let InteractionState::MultiPoint { points, .. } = state {
                    let pts = std::mem::take(points);
                    *state = InteractionState::Idle;
                    if pts.len() >= 2 {
                        return Some(
                            Action::publish(Message::AddShape(Shape::MultiPointCurve {
                                points: pts,
                            }))
                            .and_capture(),
                        );
                    }
                    return Some(Action::request_redraw().and_capture());
                }
            }
            if matches!(
                key,
                Key::Named(keyboard::key::Named::Delete | keyboard::key::Named::Backspace)
            ) && self.selected_shape.is_some()
            {
                *state = InteractionState::Idle;
                return Some(Action::publish(Message::DeleteSelected).and_capture());
            }
        }
        let cursor_pos = cursor.position_in(bounds)?;
        match event {
            Event::Mouse(mouse_event) => match mouse_event {
                mouse::Event::ButtonPressed(mouse::Button::Left) => match self.active_tool {
                    Tool::Select => {
                        // 1. Check if clicking any handle on the selected shape
                        if let Some(sel_idx) = self.selected_shape {
                            if let Some(shape) = self.shapes.get(sel_idx) {
                                for (h_idx, handle) in shape.handles().iter().enumerate() {
                                    if handle.distance(cursor_pos) <= 9.0 {
                                        *state = InteractionState::Editing(EditDrag::Handle {
                                            shape_idx: sel_idx,
                                            handle_idx: h_idx,
                                        });
                                        return Some(Action::request_redraw().and_capture());
                                    }
                                }
                            }
                        }
                        // 2. Check if clicking any shape body (topmost first)
                        for (idx, shape) in self.shapes.iter().enumerate().rev() {
                            if shape.hit_test(cursor_pos, 8.0) {
                                *state = InteractionState::Editing(EditDrag::MoveShape {
                                    shape_idx: idx,
                                    last_cursor: cursor_pos,
                                });
                                return Some(
                                    Action::publish(Message::SelectShape(Some(idx))).and_capture(),
                                );
                            }
                        }
                        // 3. Clicked empty space -> deselect
                        *state = InteractionState::Idle;
                        return Some(Action::publish(Message::SelectShape(None)).and_capture());
                    }
                    Tool::Circle | Tool::Rectangle | Tool::RoundedRect => {
                        *state = InteractionState::DraggingShape {
                            start: cursor_pos,
                            current: cursor_pos,
                        };
                        return Some(Action::request_redraw().and_capture());
                    }
                    Tool::ArrowLine => match state {
                        InteractionState::Idle => {
                            *state = InteractionState::ArrowLineStep1 {
                                start: cursor_pos,
                                end: cursor_pos,
                            };
                            return Some(Action::request_redraw().and_capture());
                        }
                        InteractionState::ArrowLineStep2 { start, end, .. } => {
                            let shape = Shape::ArrowLine {
                                start: *start,
                                control: cursor_pos,
                                end: *end,
                            };
                            *state = InteractionState::Idle;
                            return Some(Action::publish(Message::AddShape(shape)).and_capture());
                        }
                        _ => {}
                    },
                    Tool::MultiPointCurve => match state {
                        InteractionState::MultiPoint { points, .. } => {
                            points.push(cursor_pos);
                            return Some(Action::request_redraw().and_capture());
                        }
                        _ => {
                            *state = InteractionState::MultiPoint {
                                points: vec![cursor_pos],
                                cursor: cursor_pos,
                            };
                            return Some(Action::request_redraw().and_capture());
                        }
                    },
                },
                mouse::Event::CursorMoved { .. } => match state {
                    InteractionState::Editing(edit) => match edit {
                        EditDrag::Handle {
                            shape_idx,
                            handle_idx,
                        } => {
                            if let Some(mut updated) = self.shapes.get(*shape_idx).cloned() {
                                updated.move_handle(*handle_idx, cursor_pos);
                                return Some(
                                    Action::publish(Message::UpdateShape(*shape_idx, updated))
                                        .and_capture(),
                                );
                            }
                        }
                        EditDrag::MoveShape {
                            shape_idx,
                            last_cursor,
                        } => {
                            let delta = cursor_pos - *last_cursor;
                            *last_cursor = cursor_pos;
                            if let Some(mut updated) = self.shapes.get(*shape_idx).cloned() {
                                updated.translate(delta);
                                return Some(
                                    Action::publish(Message::UpdateShape(*shape_idx, updated))
                                        .and_capture(),
                                );
                            }
                        }
                    },
                    InteractionState::DraggingShape { current, .. } => {
                        *current = cursor_pos;
                        return Some(Action::request_redraw().and_capture());
                    }
                    InteractionState::ArrowLineStep1 { end, .. } => {
                        *end = cursor_pos;
                        return Some(Action::request_redraw().and_capture());
                    }
                    InteractionState::ArrowLineStep2 { control, .. } => {
                        *control = cursor_pos;
                        return Some(Action::request_redraw().and_capture());
                    }
                    InteractionState::MultiPoint { cursor, .. } => {
                        *cursor = cursor_pos;
                        return Some(Action::request_redraw().and_capture());
                    }
                    InteractionState::Idle => {}
                },
                mouse::Event::ButtonReleased(mouse::Button::Left) => match state {
                    InteractionState::Editing(_) => {
                        *state = InteractionState::Idle;
                        return Some(Action::request_redraw().and_capture());
                    }
                    InteractionState::DraggingShape { start, current } => {
                        let shape = match self.active_tool {
                            Tool::Circle => Shape::Circle {
                                center: *start,
                                radius: start.distance(*current),
                            },
                            Tool::Rectangle => make_rect(*start, *current, false),
                            Tool::RoundedRect => make_rect(*start, *current, true),
                            _ => unreachable!(),
                        };
                        *state = InteractionState::Idle;
                        return Some(Action::publish(Message::AddShape(shape)).and_capture());
                    }
                    InteractionState::ArrowLineStep1 { start, end } => {
                        *state = InteractionState::ArrowLineStep2 {
                            start: *start,
                            end: *end,
                            control: cursor_pos,
                        };
                        return Some(Action::request_redraw().and_capture());
                    }
                    _ => {}
                },
                // Right-click also finishes a multi-point curve
                mouse::Event::ButtonPressed(mouse::Button::Right) => {
                    if let InteractionState::MultiPoint { points, .. } = state {
                        let pts = std::mem::take(points);
                        *state = InteractionState::Idle;
                        if pts.len() >= 2 {
                            return Some(
                                Action::publish(Message::AddShape(Shape::MultiPointCurve {
                                    points: pts,
                                }))
                                .and_capture(),
                            );
                        }
                        return Some(Action::request_redraw().and_capture());
                    }
                }
                _ => {}
            },
            _ => {}
        }
        None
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
        let preview_color = cosmic.accent.base.into();
        let shape_color = cosmic.on_bg_color().into();
        let stroke = Stroke::default().with_color(shape_color).with_width(2.5);
        let preview_stroke = Stroke::default().with_color(preview_color).with_width(2.0);
        let committed = self.cache.draw(renderer, bounds.size(), |frame| {
            for shape in &self.shapes {
                shape.draw(frame, stroke);
            }
        });
        let mut overlay = Frame::new(renderer, bounds.size());
        if let Some(sel_idx) = self.selected_shape {
            if let Some(shape) = self.shapes.get(sel_idx) {
                let highlight = Stroke::default()
                    .with_color(Color::from_rgb(1.0, 0.8, 0.2))
                    .with_width(3.0);
                shape.draw(&mut overlay, highlight);
                let guide_stroke = Stroke::default()
                    .with_color(Color::from_rgba(1.0, 0.8, 0.2, 0.45))
                    .with_width(1.2);
                match shape {
                    Shape::ArrowLine {
                        start,
                        control,
                        end,
                    } => {
                        overlay.stroke(&Path::line(*start, *control), guide_stroke);
                        overlay.stroke(&Path::line(*control, *end), guide_stroke);
                    }
                    Shape::MultiPointCurve { points } => {
                        for w in points.windows(2) {
                            overlay.stroke(&Path::line(w[0], w[1]), guide_stroke);
                        }
                    }
                    _ => {}
                }
                // Draw draggable handles
                let handle_border = Stroke::default()
                    .with_color(Color::from_rgb(0.1, 0.1, 0.1))
                    .with_width(1.5);
                for (h_idx, handle) in shape.handles().into_iter().enumerate() {
                    let dot = Path::circle(handle, 5.5);
                    // Tint the circle center handle slightly gold to distinguish move vs. resize
                    let fill_color = if matches!(shape, Shape::Circle { .. }) && h_idx == 0 {
                        Color::from_rgb(1.0, 0.85, 0.3)
                    } else {
                        Color::WHITE
                    };
                    overlay.fill(&dot, fill_color);
                    overlay.stroke(&dot, handle_border);
                }
            }
        }
        match state {
            InteractionState::DraggingShape { start, current } => match self.active_tool {
                Tool::Circle => {
                    Shape::Circle {
                        center: *start,
                        radius: start.distance(*current),
                    }
                    .draw(&mut overlay, preview_stroke);
                }
                Tool::Rectangle => {
                    make_rect(*start, *current, false).draw(&mut overlay, preview_stroke);
                }
                Tool::RoundedRect => {
                    make_rect(*start, *current, true).draw(&mut overlay, preview_stroke);
                }
                _ => {}
            },
            InteractionState::ArrowLineStep1 { start, end } => {
                overlay.stroke(&Path::line(*start, *end), preview_stroke);
            }
            InteractionState::ArrowLineStep2 {
                start,
                end,
                control,
            } => {
                Shape::ArrowLine {
                    start: *start,
                    control: *control,
                    end: *end,
                }
                .draw(&mut overlay, preview_stroke);

                let guide_stroke = Stroke::default()
                    .with_color(Color::from_rgba(0.8, 0.8, 0.8, 0.4))
                    .with_width(1.0);
                overlay.stroke(&Path::line(*start, *control), guide_stroke);
                overlay.stroke(&Path::line(*control, *end), guide_stroke);
            }
            InteractionState::MultiPoint { points, cursor } => {
                let mut preview_pts = points.clone();
                preview_pts.push(*cursor);

                Shape::MultiPointCurve {
                    points: preview_pts,
                }
                .draw(&mut overlay, preview_stroke);
            }
            InteractionState::Idle | InteractionState::Editing(_) => {}
        }
        vec![committed, overlay.into_geometry()]
    }
}

fn hit_test_quadratic(start: Point, control: Point, end: Point, p: Point, tolerance: f32) -> bool {
    let steps = 20;
    let mut prev = start;
    for i in 1..=steps {
        let t = i as f32 / steps as f32;
        let mt = 1.0 - t;
        let curr = Point::new(
            mt * mt * start.x + 2.0 * mt * t * control.x + t * t * end.x,
            mt * mt * start.y + 2.0 * mt * t * control.y + t * t * end.y,
        );
        if dist_to_segment(p, prev, curr) <= tolerance {
            return true;
        }
        prev = curr;
    }
    false
}

fn dist_to_segment(p: Point, a: Point, b: Point) -> f32 {
    let ab = b - a;
    let ap = p - a;
    let len_sq = ab.x * ab.x + ab.y * ab.y;
    if len_sq == 0.0 {
        return a.distance(p);
    }
    let t = ((ap.x * ab.x + ap.y * ab.y) / len_sq).clamp(0.0, 1.0);
    let proj = Point::new(a.x + t * ab.x, a.y + t * ab.y);
    proj.distance(p)
}

fn make_rect(p1: Point, p2: Point, is_round: bool) -> Shape {
    let x = p1.x.min(p2.x);
    let y = p1.y.min(p2.y);
    let width = (p1.x - p2.x).abs();
    let height = (p1.y - p2.y).abs();
    Shape::Rectangle {
        top_left: Point::new(x, y),
        size: Size::new(width, height),
        is_round,
    }
}
