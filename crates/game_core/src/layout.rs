//! HUD in a safe area with a nominal height of 400 logical units.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Map,
    Speed,
    Rpm,
    Lap,
    Divider,
    Position,
    Fps,
    Pause,
    Wheel,
    Left,
    Right,
    Tilt,
    Down,
    Gear,
    Up,
    Brake,
    Gas,
    Hand,
    Camera,
}
use Part::*;
pub const PARTS: [Part; 19] = [
    Map, Speed, Rpm, Lap, Divider, Position, Fps, Pause, Wheel, Left, Right, Tilt, Down, Gear, Up,
    Brake, Gas, Hand, Camera,
];
pub struct Layout {
    pub width: f32,
    pub height: f32,
    pub size: f32,
    pub offset: f32,
    pub lift: f32,
    pub style: i32,
}
impl Layout {
    pub fn rect(&self, p: Part) -> [f32; 4] {
        let w = self.width;
        let h = self.height;
        let s = (0.68 + self.size * 0.0035) * if self.style == 2 { 0.87 } else { 1. };
        let x = 14. + self.offset * 0.42;
        let y = h - 14. - self.lift * 0.42;
        let c = w / 2.;
        let mut r = match p {
            Map => [15., 12., 114., 69.],
            Speed => [15., 81., 114., 36.],
            Rpm => [15., 117., 114., 4.],
            Lap => [c - 106., 13., 105., 34.],
            Divider => [c - 1., 13., 2., 34.],
            Position => [c + 1., 13., 105., 34.],
            Pause => [w - 60., 12., 44., 42.],
            Fps => [w - 206., 12., 140., 42.],
            Gear => [c - 23., h - 62., 46., 46.],
            Down => [c - 76., h - 62., 46., 46.],
            Up => [c + 30., h - 62., 46., 46.],
            Wheel => [x, y - 151. * s, 151. * s, 151. * s],
            Tilt => [x, y - 44., 100., 44.],
            Left => [x, y - 75. * s, 70. * s, 75. * s],
            Right => [x + 78. * s, y - 75. * s, 70. * s, 75. * s],
            Brake => [w - x - 145. * s, y - 86. * s, 67. * s, 86. * s],
            Gas => [w - x - 68. * s, y - 105. * s, 68. * s, 105. * s],
            Hand => [w - x - 145. * s, y - 143. * s, 67. * s, 49. * s],
            Camera => [w - x - 68. * s, y - 162. * s, 68. * s, 49. * s],
        };
        if self.style == 1 && matches!(p, Wheel | Left | Right | Tilt | Gas | Brake | Hand | Camera)
        {
            r[0] = w - r[0] - r[2];
        }
        r
    }
}
#[test]
fn landscape_layouts_do_not_overlap() {
    for aspect in [16., 18., 19.5, 20.] {
        for style in 0..3 {
            for size in [30., 75., 100.] {
                for mode in 0..3 {
                    let l = Layout {
                        width: 400. * aspect / 9. - 80.,
                        height: 400.,
                        size,
                        offset: 100.,
                        lift: 100.,
                        style,
                    };
                    let mut placed = Vec::new();
                    for p in PARTS {
                        if match p {
                            Wheel => mode != 1,
                            Left | Right => mode != 0,
                            Tilt => mode != 2,
                            _ => false,
                        } {
                            continue;
                        }
                        let [x, y, w, h] = l.rect(p);
                        assert!(x >= 0. && y >= 0. && x + w <= l.width && y + h <= l.height);
                        for &(a, b, c, d) in &placed {
                            assert!(
                                x + w <= a || a + c <= x || y + h <= b || b + d <= y,
                                "{p:?}"
                            );
                        }
                        placed.push((x, y, w, h));
                    }
                }
            }
        }
    }
}
