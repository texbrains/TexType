//! An equation's size: the type sizes in its settings (EQN_PREFS), the first of which (full) is the size of its
//! ordinary characters. A dimension array is a count, then per dimension a unit nibble (0 in, 1 cm, 2 pt, 3 pc,
//! 4 %) and decimal digit nibbles (A '.', B '-') ending with F.

use super::mtef::{Mtef, Record};

/// One dimension as stored: its unit and its digits, kept as text so an unchanged one is written back as it was.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dimension {
    pub unit: u8,
    pub digits: String,
}

pub const PERCENT: u8 = 4;

impl Dimension {
    pub fn value(&self) -> f64 {
        self.digits
            .parse()
            .expect("a dimension's digits are checked when the equation is read")
    }

    /// In points, for an absolute unit.
    pub fn points(&self) -> Option<f64> {
        let value = self.value();
        match self.unit {
            0 => Some(value * 72.0),
            1 => Some(value * 72.0 / 2.54),
            2 => Some(value),
            3 => Some(value * 12.0),
            _ => None,
        }
    }
}

/// A dimension array's dimensions (checked when the equation was read: `mtef`).
pub fn dimensions(bytes: &[u8]) -> Vec<Dimension> {
    let Some((&count, rest)) = bytes.split_first() else {
        return Vec::new();
    };
    let nibbles: Vec<u8> = rest.iter().flat_map(|b| [b >> 4, b & 0x0F]).collect();
    let (mut out, mut at) = (Vec::new(), 0);
    while out.len() < usize::from(count) && at < nibbles.len() {
        let unit = nibbles[at];
        at += 1;
        let mut digits = String::new();
        while at < nibbles.len() && nibbles[at] != 0x0F {
            digits.push(match nibbles[at] {
                0x0A => '.',
                0x0B => '-',
                d => char::from(b'0' + d),
            });
            at += 1;
        }
        at += 1;
        out.push(Dimension { unit, digits });
    }
    out
}

/// The bytes of a dimension array.
pub fn array_bytes(dimensions: &[Dimension]) -> Vec<u8> {
    let mut nibbles = Vec::new();
    for dimension in dimensions {
        nibbles.push(dimension.unit);
        nibbles.extend(dimension.digits.bytes().map(|c| match c {
            b'.' => 0x0A,
            b'-' => 0x0B,
            d => d - b'0',
        }));
        nibbles.push(0x0F);
    }
    if nibbles.len() % 2 == 1 {
        nibbles.push(0);
    }
    let mut bytes = vec![dimensions.len() as u8];
    bytes.extend(nibbles.chunks(2).map(|pair| pair[0] << 4 | pair[1]));
    bytes
}

/// The equation's full size in points; MathType's default (12 pt) when its settings do not give a positive one in
/// points (a size of 0 cannot be scaled to another).
pub fn full_size_pt(mtef: &Mtef) -> f64 {
    prefs_sizes(mtef)
        .and_then(|sizes| sizes.first().and_then(Dimension::points))
        .filter(|points| *points > 0.0)
        .unwrap_or(12.0)
}

/// Sets the full size to `size_pt` points: every size given in an absolute unit is scaled by the same factor (a
/// script keeps its share of the full size, as when MathType's sizes are all defined relative to it); sizes given
/// as percentages follow the full size by themselves. An equation without size settings, or already of that size,
/// is left as it is.
pub fn set_full_size(mtef: &mut Mtef, size_pt: f64) {
    let factor = size_pt / full_size_pt(mtef);
    if (factor - 1.0).abs() < 1e-9 {
        return;
    }
    let Some(prefs) = mtef.records.iter_mut().find_map(|record| match record {
        Record::EqnPrefs(prefs) => Some(prefs),
        _ => None,
    }) else {
        return;
    };
    let mut sizes = dimensions(&prefs.sizes);
    for size in &mut sizes {
        if let Some(points) = size.points() {
            size.unit = 2;
            size.digits = decimal(points * factor);
        }
    }
    prefs.sizes = array_bytes(&sizes);
}

fn prefs_sizes(mtef: &Mtef) -> Option<Vec<Dimension>> {
    mtef.records.iter().find_map(|record| match record {
        Record::EqnPrefs(prefs) => Some(dimensions(&prefs.sizes)),
        _ => None,
    })
}

/// A size in points with at most three decimals, without trailing zeros (10.5, 6.125, 18).
fn decimal(points: f64) -> String {
    let text = format!("{:.3}", (points * 1000.0).round() / 1000.0);
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mathtype::write;

    #[test]
    fn mathtype_7s_sizes_read_and_write_back_unchanged() {
        // a new equation's sizes, as MathType 7.9 writes them: 12 pt, 7, 5, 18, 12 pt, 75 %, 150 %, 1 pt
        let mtef = write::from_mathml("<math><mi>x</mi></math>", false).unwrap();
        let Some(Record::EqnPrefs(prefs)) = mtef
            .records
            .iter()
            .find(|r| matches!(r, Record::EqnPrefs(_)))
        else {
            panic!("a new equation has settings");
        };
        let sizes = dimensions(&prefs.sizes);
        let shown: Vec<(u8, &str)> = sizes.iter().map(|d| (d.unit, d.digits.as_str())).collect();
        assert_eq!(
            shown,
            [
                (2, "12"),
                (2, "7"),
                (2, "5"),
                (2, "18"),
                (2, "12"),
                (4, "75"),
                (4, "150"),
                (2, "1")
            ]
        );
        assert_eq!(array_bytes(&sizes), prefs.sizes);
        assert_eq!(full_size_pt(&mtef), 12.0);
    }

    #[test]
    fn a_new_full_size_scales_the_absolute_sizes_and_keeps_percentages() {
        let mut mtef = write::from_mathml("<math><mi>x</mi></math>", true).unwrap();
        let original = mtef.clone();
        set_full_size(&mut mtef, 12.0);
        assert_eq!(mtef, original, "the same size changes nothing");
        set_full_size(&mut mtef, 10.5);
        assert_eq!(full_size_pt(&mtef), 10.5);
        let Some(Record::EqnPrefs(prefs)) = mtef
            .records
            .iter()
            .find(|r| matches!(r, Record::EqnPrefs(_)))
        else {
            panic!("settings");
        };
        let shown: Vec<String> = dimensions(&prefs.sizes)
            .iter()
            .map(|d| format!("{}:{}", d.unit, d.digits))
            .collect();
        assert_eq!(
            shown,
            ["2:10.5", "2:6.125", "2:4.375", "2:15.75", "2:10.5", "4:75", "4:150", "2:0.875"]
        );
    }
}
