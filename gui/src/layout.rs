use crate::geometry::{Rect, Size};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    Row,
    Column,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Track {
    pub basis: u32,
    pub min: u32,
    pub max: u32,
    pub flex: u16,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayoutError {
    OutputTooSmall,
    InvalidTrack,
    InsufficientSpace,
}

pub fn inset(bounds: Rect, padding: u32) -> Rect {
    let p = (padding as i64)
        .min(bounds.width as i64 / 2)
        .min(bounds.height as i64 / 2) as u32;
    Rect::new(
        bounds.x.saturating_add(p as i32),
        bounds.y.saturating_add(p as i32),
        bounds.width - p * 2,
        bounds.height - p * 2,
    )
}
pub fn stack(bounds: Rect, _children: usize) -> Rect {
    bounds
}

/// Distributes a row or column over caller-provided tracks with bounded flex sizing.
pub fn arrange_line(
    bounds: Rect,
    axis: Axis,
    tracks: &[Track],
    spacing: u32,
    out: &mut [Rect],
) -> Result<(), LayoutError> {
    if out.len() < tracks.len() {
        return Err(LayoutError::OutputTooSmall);
    }
    if tracks
        .iter()
        .any(|t| t.min > t.max || t.basis < t.min || t.basis > t.max)
    {
        return Err(LayoutError::InvalidTrack);
    }
    if tracks.is_empty() {
        return Ok(());
    }
    let total = if axis == Axis::Row {
        bounds.width
    } else {
        bounds.height
    };
    let gaps = spacing.saturating_mul((tracks.len() - 1) as u32);
    let available = total.saturating_sub(gaps);
    let basis_sum: u64 = tracks.iter().map(|t| t.basis as u64).sum();
    let flex_sum: u64 = tracks.iter().map(|t| t.flex as u64).sum();
    if basis_sum > available as u64 {
        return Err(LayoutError::InsufficientSpace);
    }
    let remaining = available - basis_sum as u32;
    let mut pos = if axis == Axis::Row {
        bounds.x
    } else {
        bounds.y
    };
    for (i, t) in tracks.iter().enumerate() {
        let extra = if flex_sum == 0 {
            0
        } else {
            ((remaining as u64 * t.flex as u64) / flex_sum) as u32
        };
        let extent = t.basis.saturating_add(extra).min(t.max).min(available);
        out[i] = if axis == Axis::Row {
            Rect::new(pos, bounds.y, extent, bounds.height)
        } else {
            Rect::new(bounds.x, pos, bounds.width, extent)
        };
        pos = pos
            .saturating_add(extent as i32)
            .saturating_add(spacing as i32);
    }
    Ok(())
}
pub fn grid(
    bounds: Rect,
    columns: usize,
    rows: usize,
    spacing: u32,
    out: &mut [Rect],
) -> Result<(), LayoutError> {
    if columns == 0 || rows == 0 || columns.checked_mul(rows).is_none_or(|n| n > out.len()) {
        return Err(LayoutError::OutputTooSmall);
    }
    let total_gaps_x = spacing.saturating_mul(columns.saturating_sub(1) as u32);
    let total_gaps_y = spacing.saturating_mul(rows.saturating_sub(1) as u32);
    let cell_w = bounds.width.saturating_sub(total_gaps_x) / columns as u32;
    let cell_h = bounds.height.saturating_sub(total_gaps_y) / rows as u32;
    for row in 0..rows {
        for col in 0..columns {
            let i = row * columns + col;
            let x = bounds.x as i64 + col as i64 * (cell_w as i64 + spacing as i64);
            let y = bounds.y as i64 + row as i64 * (cell_h as i64 + spacing as i64);
            out[i] = Rect::new(
                x.clamp(i32::MIN as i64, i32::MAX as i64) as i32,
                y.clamp(i32::MIN as i64, i32::MAX as i64) as i32,
                cell_w,
                cell_h,
            );
        }
    }
    Ok(())
}
pub fn clamp_size(size: Size, min: Size, max: Size) -> Size {
    Size {
        width: size.width.clamp(min.width, max.width),
        height: size.height.clamp(min.height, max.height),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn row_column_padding_and_flex_are_bounded() {
        let tracks = [
            Track {
                basis: 10,
                min: 5,
                max: 40,
                flex: 1,
            },
            Track {
                basis: 10,
                min: 5,
                max: 40,
                flex: 1,
            },
        ];
        let mut out = [Rect::default(); 2];
        arrange_line(Rect::new(0, 0, 50, 20), Axis::Row, &tracks, 2, &mut out).unwrap();
        assert_eq!(out[0].width, 24);
        assert_eq!(out[1].x, 26);
        assert_eq!(out[1].width, 24);
        let mut cells = [Rect::default(); 6];
        grid(Rect::new(0, 0, 100, 80), 3, 2, 4, &mut cells).unwrap();
        assert_eq!(cells[5], Rect::new(68, 42, 30, 38));
        assert_eq!(inset(Rect::new(0, 0, 10, 10), 9), Rect::new(5, 5, 0, 0));
    }
    #[test]
    fn rejects_invalid_track_and_small_output() {
        let tracks = [Track {
            basis: 8,
            min: 9,
            max: 4,
            flex: 0,
        }];
        assert_eq!(
            arrange_line(Rect::default(), Axis::Row, &tracks, 0, &mut []),
            Err(LayoutError::OutputTooSmall)
        );
        let mut out = [Rect::default(); 1];
        assert_eq!(
            arrange_line(Rect::default(), Axis::Row, &tracks, 0, &mut out),
            Err(LayoutError::InvalidTrack)
        );
    }
}
