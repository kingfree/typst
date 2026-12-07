//! Punctuation spacing.
//!
//! Fullwidth punctuation is not set at its natural width in every position:
//! Chinese and Japanese typography trim the half of the em box that is free of
//! ink at the start and end of a line and between consecutive marks. The
//! spacing is modeled as a table of three values per position, like the
//! `文字組版` settings of `InDesign`: the minimum, desired and maximum advance of
//! a mark at the start of a line, in the middle of a line and at its end.

use typst_library::layout::Em;
use typst_library::text::{Kinsoku, PunctAdjust};

use super::shaping::Adjustability;

/// Where a punctuation mark sits within its line.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum Position {
    /// The first item of a line.
    Start,
    /// Anywhere else.
    Mid,
    /// The last item of a line.
    End,
}

/// The spacing of a punctuation mark: The advance it may take at minimum, the
/// one it takes by default and the one it may take at most.
#[derive(Debug, Copy, Clone)]
pub struct Spacing {
    pub min: Em,
    pub desired: Em,
    pub max: Em,
}

impl Spacing {
    /// The spacing of a mark that is never adjusted.
    pub fn rigid(width: Em) -> Self {
        Self { min: width, desired: width, max: width }
    }

    /// The adjustability of a mark with this spacing: It may be shrunk to
    /// `min` and stretched to `max` on the side that is free of ink.
    pub fn adjustability(self, side: Side) -> Adjustability {
        let shrink = self.desired - self.min;
        let stretch = self.max - self.desired;
        match side {
            Side::Left => Adjustability {
                stretchability: (stretch, Em::zero()),
                shrinkability: (shrink, Em::zero()),
            },
            Side::Right => Adjustability {
                stretchability: (Em::zero(), stretch),
                shrinkability: (Em::zero(), shrink),
            },
            Side::Both => Adjustability {
                stretchability: (stretch / 2.0, stretch / 2.0),
                shrinkability: (shrink / 2.0, shrink / 2.0),
            },
        }
    }
}

/// The class of a punctuation mark, by where its ink sits within the em box.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum Class {
    /// The ink sits in the left half (句読点, closing brackets).
    Left,
    /// The ink sits in the right half (opening brackets).
    Right,
    /// The ink sits in the middle (中点, and the marks of the CNS style).
    Center,
}

/// The side of a mark that is free of ink and may be given up.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum Side {
    Left,
    Right,
    Both,
}

impl Class {
    /// The side of the mark that is free of ink.
    pub fn side(self) -> Side {
        match self {
            Class::Left => Side::Right,
            Class::Right => Side::Left,
            Class::Center => Side::Both,
        }
    }
}

/// The spacing of a mark at its position in the line.
///
/// In the middle of a line, a mark may be compressed to half an em box (`CLReq`
/// 3.1.6, `JLReq` 3.1), but it is never stretched. At the start and end of a
/// line, the half of the em box that is free of ink is trimmed away: an opening
/// bracket at the start of a line and a closing bracket or a 句読点 at its end.
/// `width` is the mark's current advance and `free` how much of the free half
/// is still left (the consecutive-punctuation rules may already have consumed
/// some of it).
///
/// With `Kinsoku::PushIn` the mark may also be squeezed completely, which is
/// what pulls a character that may not start or end a line onto the line
/// (追込み); with `Kinsoku::PushOut` it keeps its desired width and the
/// character is moved to the next line (追出し).
///
/// `solid` and `half` fix the mark's width while it is shaped, so they do not
/// adjust it at the line boundaries; `solid` also keeps the full box in the
/// middle of a line.
pub fn spacing(
    class: Class,
    position: Position,
    width: Em,
    free: Em,
    adjust: PunctAdjust,
    kinsoku: Kinsoku,
) -> Option<Spacing> {
    match (class, position) {
        (_, Position::Mid) => Some(match adjust {
            PunctAdjust::Solid => Spacing::rigid(width),
            _ => Spacing { min: width / 2.0, desired: width, max: width },
        }),

        (Class::Right, Position::Start) | (Class::Left, Position::End)
            if !matches!(adjust, PunctAdjust::Solid | PunctAdjust::Half) =>
        {
            let desired = width - free;
            Some(Spacing {
                min: match kinsoku {
                    Kinsoku::PushIn => Em::zero(),
                    Kinsoku::PushOut => desired,
                },
                desired,
                max: desired,
            })
        }

        // A mark that may not occur at this boundary (句読点 cannot start a
        // line, an opening bracket cannot end one) keeps its mid-line spacing.
        _ => None,
    }
}

/// The spacing of a mark in the middle of a line.
pub fn mid_spacing(class: Class, width: Em, adjust: PunctAdjust) -> Spacing {
    spacing(class, Position::Mid, width, Em::zero(), adjust, Kinsoku::PushOut)
        .unwrap_or_else(|| Spacing::rigid(width))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mid_spacing() {
        let s = mid_spacing(Class::Left, Em::one(), PunctAdjust::Auto);
        assert_eq!(s.min, Em::new(0.5));
        assert_eq!(s.desired, Em::one());
        assert_eq!(s.max, Em::one());

        // `solid` never compresses.
        let s = mid_spacing(Class::Left, Em::one(), PunctAdjust::Solid);
        assert_eq!(s.min, Em::one());
    }

    #[test]
    fn test_boundary_spacing() {
        // An opening bracket at the start of a line and a closing bracket or
        // 句読点 at its end give up the half of the em box that is free of ink.
        let s = spacing(
            Class::Right,
            Position::Start,
            Em::one(),
            Em::new(0.5),
            PunctAdjust::Auto,
            Kinsoku::PushOut,
        )
        .unwrap();
        assert_eq!(s.desired, Em::new(0.5));
        assert_eq!(s.min, Em::new(0.5));

        // With push-in the mark may be squeezed to zero.
        let s = spacing(
            Class::Left,
            Position::End,
            Em::one(),
            Em::new(0.5),
            PunctAdjust::Auto,
            Kinsoku::PushIn,
        )
        .unwrap();
        assert_eq!(s.min, Em::zero());
        assert_eq!(s.desired, Em::new(0.5));

        // If the consecutive-punctuation rules already consumed the free half,
        // nothing is trimmed.
        let s = spacing(
            Class::Left,
            Position::End,
            Em::new(0.5),
            Em::zero(),
            PunctAdjust::Auto,
            Kinsoku::PushOut,
        )
        .unwrap();
        assert_eq!(s.desired, Em::new(0.5));

        // A mark that may not occur at the boundary keeps its mid-line
        // spacing.
        assert!(
            spacing(
                Class::Left,
                Position::Start,
                Em::one(),
                Em::new(0.5),
                PunctAdjust::Auto,
                Kinsoku::PushOut,
            )
            .is_none()
        );
        assert!(
            spacing(
                Class::Center,
                Position::End,
                Em::one(),
                Em::new(0.25),
                PunctAdjust::Auto,
                Kinsoku::PushOut,
            )
            .is_none()
        );

        // `solid` and `half` fix the width while the mark is shaped.
        assert!(
            spacing(
                Class::Left,
                Position::End,
                Em::one(),
                Em::new(0.5),
                PunctAdjust::Solid,
                Kinsoku::PushIn,
            )
            .is_none()
        );
        assert!(
            spacing(
                Class::Left,
                Position::End,
                Em::one(),
                Em::new(0.5),
                PunctAdjust::Half,
                Kinsoku::PushIn,
            )
            .is_none()
        );
    }

    #[test]
    fn test_side() {
        assert_eq!(Class::Left.side(), Side::Right);
        assert_eq!(Class::Right.side(), Side::Left);
        assert_eq!(Class::Center.side(), Side::Both);
    }
}

