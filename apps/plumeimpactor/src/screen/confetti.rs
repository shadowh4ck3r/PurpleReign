//! A short confetti burst for a finished install.

use std::time::Instant;

use iced::widget::canvas::{self, Frame, Geometry, Path};
use iced::{Color, Point, Rectangle, Renderer, Size, Theme, Vector, mouse};

pub const SECONDS: f32 = 4.0;
const PIECES: u32 = 160;

#[derive(Debug, Clone, Copy)]
pub struct Confetti {
    pub started: Instant,
}

impl Confetti {
    pub fn new() -> Self {
        Self {
            started: Instant::now(),
        }
    }

    pub fn finished(&self) -> bool {
        self.started.elapsed().as_secs_f32() >= SECONDS
    }
}

/// A repeatable number from 0 to 1 for one property of one piece.
fn spread(piece: u32, salt: u32) -> f32 {
    let mut x = piece.wrapping_mul(0x9E37_79B9) ^ salt.wrapping_mul(0x85EB_CA6B);
    x ^= x >> 16;
    x = x.wrapping_mul(0x7FEB_352D);
    x ^= x >> 15;
    (x % 10_000) as f32 / 10_000.0
}

impl<Message> canvas::Program<Message> for Confetti {
    type State = ();

    fn draw(
        &self,
        _state: &(),
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let colors = [
            Color::from_rgb8(0xA7, 0x6B, 0xFA),
            Color::from_rgb8(0x7C, 0x3A, 0xED),
            Color::from_rgb8(0xF5, 0xC1, 0x4B),
            Color::from_rgb8(0xF4, 0x72, 0xB6),
            Color::from_rgb8(0xF5, 0xED, 0xE6),
        ];
        let time = self.started.elapsed().as_secs_f32();
        let fade = (SECONDS - time).clamp(0.0, 1.0);
        let mut frame = Frame::new(renderer, bounds.size());

        for i in 0..PIECES {
            // Each piece starts a little above the window and falls past the bottom.
            let delay = spread(i, 1) * 0.8;
            let age = time - delay;
            if age < 0.0 {
                continue;
            }
            let speed = 0.25 + spread(i, 2) * 0.3;
            let sway = (age * (2.0 + spread(i, 3) * 3.0) + spread(i, 4) * 6.3).sin();
            let x = spread(i, 5) * bounds.width + sway * 24.0;
            let y = -20.0 + bounds.height * (speed * age + 0.08 * age * age);
            if y > bounds.height + 20.0 {
                continue;
            }
            let color = Color {
                a: fade,
                ..colors[i as usize % colors.len()]
            };
            let size = Size::new(6.0 + spread(i, 6) * 6.0, 4.0 + spread(i, 7) * 4.0);
            frame.with_save(|frame| {
                frame.translate(Vector::new(x, y));
                frame.rotate(age * (spread(i, 8) * 10.0 - 5.0));
                let corner = Point::new(-size.width / 2.0, -size.height / 2.0);
                frame.fill(&Path::rectangle(corner, size), color);
            });
        }

        vec![frame.into_geometry()]
    }
}
