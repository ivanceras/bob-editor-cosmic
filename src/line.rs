use cosmic::app::{Core, Settings, Task};
use cosmic::iced::keyboard::{self, Key};
use cosmic::iced::mouse::{self, Cursor};
use cosmic::iced::widget::canvas::{self, Action, Canvas, Event, Frame, Geometry, Path, Stroke};
use cosmic::iced::widget::pane_grid::{self, PaneGrid};
use cosmic::iced::widget::scrollable::{self, Scrollable};
use cosmic::iced::widget::text::Wrapping;
use cosmic::iced::widget::text_editor;
use cosmic::iced::{
    Alignment, Background, Border, Color, Length, Point, Radius, Rectangle, Size, Vector,
};
use cosmic::widget::canvas::{Event as CanvasEvent, LineCap, LineDash, LineJoin, Program};
use cosmic::widget::menu::{self, Item as MenuItem, Tree as MenuTree};
use cosmic::widget::RcElementWrapper;
use cosmic::widget::{self, button, column, container, row, text, text_input, tooltip};
use cosmic::{Application, Element, Renderer, Theme};

#[derive(Debug, Clone, Copy)]
pub struct Line {
    pub start: Point,
    pub end: Point,
}

impl Line {
    pub fn new(start: Point, end: Point) -> Self {
        Self { start, end }
    }

    /// Draws a line aligned with `line`, a solid circle at `line.start`,
    /// and a solid triangular arrowhead at `line.end` pointing in the line's direction.
    pub fn draw_connector_line(
        &self,
        frame: &mut Frame,
        color: Color,
        stroke_width: f32,
        dot_radius: f32,
        arrow_length: f32,
    ) {
        let dx = self.end.x - self.start.x;
        let dy = self.end.y - self.start.y;
        let len = dx.hypot(dy);

        // Handle zero-length lines gracefully by drawing just the starting dot
        if len < f32::EPSILON {
            let dot = Path::circle(self.start, dot_radius);
            frame.fill(&dot, color);
            return;
        }

        // Angle of the line in radians
        let angle = dy.atan2(dx);
        let head_spread = std::f32::consts::FRAC_PI_6; // 30 degrees half-angle

        // Stop the line stroke slightly before `line.end` so a round cap doesn't poke past the sharp arrow tip
        let shaft_end = Point::new(
            self.end.x - (arrow_length * 0.65) * angle.cos(),
            self.end.y - (arrow_length * 0.65) * angle.sin(),
        );

        // 1. Draw the main line shaft
        let shaft = Path::line(self.start, shaft_end);
        frame.stroke(
            &shaft,
            Stroke::default()
                .with_width(stroke_width)
                .with_color(color)
                .with_line_cap(LineCap::Round),
        );

        // 2. Draw the solid dot at the starting point
        let start_dot = Path::circle(self.start, dot_radius);
        frame.fill(&start_dot, color);

        // 3. Draw the solid triangular arrowhead pointing along `angle` at `line.end`
        let left_wing = Point::new(
            self.end.x - arrow_length * (angle - head_spread).cos(),
            self.end.y - arrow_length * (angle - head_spread).sin(),
        );
        let right_wing = Point::new(
            self.end.x - arrow_length * (angle + head_spread).cos(),
            self.end.y - arrow_length * (angle + head_spread).sin(),
        );

        let arrowhead = Path::new(|builder| {
            builder.move_to(self.end);
            builder.line_to(left_wing);
            builder.line_to(right_wing);
            builder.close();
        });

        frame.fill(&arrowhead, color);
    }
}
