//! What each structure kind of the command table (crate::commands::Structure) reads and builds: the atom of the
//! kind, from the entry's parameters. Ported from ui/kernel/src/kernel/latex-commands (one definition there per
//! group of names, here per kind). Also the package commands (physics, braket.sty, bbm: definitions read by their
//! signature; braket.sty's bars and siunitx: the entries' `Reading`s) and how an edited slot of one is written back.

use crate::commands::kinds::{Fraction, Limits, Space};
use crate::commands::{Command, Structure};
use crate::parse::atom::{arg_atoms, AtomId, AtomOptions, Tree};
use crate::parse::atoms::macro_atom::ArgumentWriter;
use crate::parse::atoms::CreateOptions;
use crate::parse::parser::Parser;
use crate::parse::registry::{CreateAtomOptions, Function};
use crate::parse::types::{self, Argument, AtomType};

mod accents;
mod boxes;
mod enclose;
pub mod environments;
mod fractions;
pub mod kernel_body;
pub mod kernel_braket;
pub mod kernel_packages;
pub mod kernel_siunitx;
pub mod kernel_xparse;
mod lines;
mod operators;
mod packages;
mod stacks;
mod styles;

/// What the parser does with a structure entry: its reading and its atom; None for the kinds the parser reads
/// itself (Structure::read_by_parser).
pub fn function(c: &'static Command, s: &'static Structure) -> Option<Function> {
    let name = c.names[0];
    use Structure as S;
    Some(match *s {
        S::Operator {
            text,
            limits,
            function,
            variant,
            upright,
        } => operators::operator(text, limits_of(limits), function, variant, upright),
        S::BigOperator {
            char,
            limits,
            variant,
            ..
        } => operators::big_operator(char, limits_of(limits), variant),
        S::MathOperator => operators::math_operator(),
        S::OperatorName { limits } => operators::operator_name(limits_of(limits)),
        S::MathClass(class) => operators::math_class(crate::parse::registry::atom_type(class)),
        S::Radical => operators::radical(),
        S::Middle => operators::middle(),
        S::SizedDelimiter { class, size } => operators::sized_delimiter(class, size),
        S::Negation { equals } => operators::negation(equals),
        S::Fraction(f) => match f {
            Fraction::Command { bar, delims, style } => fractions::command(bar, delims, style),
            Fraction::Continued => fractions::continued(),
            Fraction::Infix { bar, delims, .. } => fractions::infix(bar, delims),
            Fraction::InfixDelims { bar } => fractions::infix_delims(bar),
            Fraction::Above { delims } => fractions::above(delims),
            Fraction::General => fractions::general(),
            Fraction::Partial => fractions::partial(),
        },
        S::Space(form) => match form {
            Space::Named | Space::Muskip | Space::NoBreak => boxes::space(),
            Space::Value { .. } => boxes::space_value(),
            Space::Root { .. } => boxes::root_space(),
        },
        S::Style { mode, set, .. } => styles::style(mode.map(parse_mode), set),
        S::UnicodeAlphabet(_) => styles::unicode_alphabet(),
        S::Size(size) => styles::size(size),
        S::FontSetting { key, default } => styles::font_setting(key, default),
        S::Bold { .. } => styles::bold(),
        S::Color { .. } => styles::color(),
        S::ColorBox => styles::color_box(),
        S::Text => styles::text(),
        S::MathStyle(_) => styles::math_style(),
        S::Emphasis { switch } => styles::emphasis(switch),
        S::Wrapped { math } => styles::wrapped(name, math),
        S::Tooltip { content } => styles::tooltip(parse_mode(content)),
        S::FrameColorBox => boxes::frame_color_box(),
        S::BBox => boxes::bbox(),
        S::Boxed => boxes::boxed_math(),
        S::TextBox { options, .. } => boxes::text_box(options),
        S::Annotation { written, .. } => boxes::annotation(written),
        S::MathChoice => boxes::math_choice(),
        S::CharCode => boxes::char_code(),
        S::Rule => boxes::rule(),
        S::Phantom {
            width,
            height,
            depth,
        } => boxes::phantom(width, height, depth),
        S::Smash => boxes::smash(),
        S::Lap { align, .. } => boxes::lap(align),
        S::Raise { lower } => boxes::raise(name, lower),
        S::Slot => boxes::slot(),
        S::Register => boxes::register(),
        S::Line { .. } => stacks::line(),
        S::Stack(form) => stacks::stack(form),
        S::OverArrow { under, class, .. } => stacks::over_arrow(under, class),
        S::ExtensibleArrow(_) => stacks::extensible_arrow(),
        S::Bracket { .. } => stacks::bracket(),
        S::Accent { char } => accents::accent(char),
        S::WideAccent => accents::wide_accent(),
        S::Arc { under } => accents::arc(under),
        S::UnderTilde => accents::under_tilde(),
        S::TextAccent {
            letters,
            accented,
            fallback,
        } => accents::text_accent(letters, accented, fallback),
        S::Enclose => enclose::enclose(),
        S::Cancel { notations } => enclose::cancel(notations),
        S::CancelTo => enclose::cancel_to(),
        S::Indices { .. } => packages::indices(),
        S::Tensor { .. } => packages::tensor(),
        S::Chemistry { units } => packages::chemistry(units),
        S::ChemArrow => packages::chem_arrow(),
        S::ChemLap => packages::chem_lap(),
        S::ChemSpace => boxes::space(),
        S::DisplayLines => lines::display_lines(),
        S::Substack => lines::substack(),
        S::Tag { .. } | S::Intertext { .. } => lines::text_line(),
        S::Label => lines::label(name),
        S::NoTag => lines::no_tag(),
        S::Placeholder
        | S::LengthSetting { .. }
        | S::MacroDefinition { .. }
        | S::TableRule(_)
        | S::Cell(_) => return None,
        // the layouts of defined commands, never an entry's structure
        S::Modulo { .. } | S::Sideset | S::Pmb | S::Dots(_) | S::CenteredColon | S::Bbm => {
            return None
        }
    })
}

/// How an edited slot of a package command is written back into its source, by the slot kind its signature
/// names (crate::commands::args); none: the slot's LaTeX.
pub fn slot_writer(kind: &str) -> Option<ArgumentWriter> {
    Some(match kind {
        "matrix" => kernel_body::write_matrix,
        "text" => kernel_body::write_text,
        "si-number" => kernel_siunitx::write_number,
        "si-unit" => kernel_siunitx::write_unit,
        "si-angle" => kernel_siunitx::write_angle,
        _ => return None,
    })
}

fn limits_of(limits: Limits) -> types::Limits {
    match limits {
        Limits::Auto => types::Limits::Auto,
        Limits::Adjacent => types::Limits::Adjacent,
        Limits::OverUnder => types::Limits::OverUnder,
    }
}

fn parse_mode(mode: crate::commands::Mode) -> types::ParseMode {
    match mode {
        crate::commands::Mode::Text => types::ParseMode::Text,
        _ => types::ParseMode::Math,
    }
}

/// `{ ...options }` for a class constructor: mode, command, style and arguments.
fn base(o: &CreateAtomOptions) -> CreateOptions {
    CreateOptions {
        mode: Some(o.mode),
        command: Some(o.command.clone()),
        style: Some(o.style.clone()),
        args: Some(o.args.clone()),
    }
}

/// `{ ...options }` for the Atom constructor.
fn atom_options(o: &CreateAtomOptions) -> AtomOptions {
    AtomOptions {
        mode: Some(o.mode),
        command: Some(o.command.clone()),
        style: Some(o.style.clone()),
        args: Some(o.args.clone()),
        ..Default::default()
    }
}

/// `new Atom({ ...options, type, body })`
fn plain_atom(
    p: &mut Parser,
    o: &CreateAtomOptions,
    type_: Option<AtomType>,
    body: Option<Vec<AtomId>>,
) -> AtomId {
    p.tree.new_atom(AtomOptions {
        type_,
        body,
        ..atom_options(o)
    })
}

/// argAtoms(options.args[i])
fn arg(o: &CreateAtomOptions, i: usize) -> Vec<AtomId> {
    arg_atoms(o.arg(i))
}

/// A string argument, if given.
fn arg_str(o: &CreateAtomOptions, i: usize) -> Option<&str> {
    o.arg(i).and_then(Argument::as_str)
}

/// The argument `i` of an atom, as `atom.args[i]`.
fn atom_arg(tree: &Tree, id: AtomId, i: usize) -> Option<&Argument> {
    tree.atom(id)
        .args
        .as_ref()
        .and_then(|a| a.get(i))
        .and_then(Option::as_ref)
}

/// A command name without its backslash.
fn name(command: &str) -> &str {
    command.strip_prefix('\\').unwrap_or(command)
}
