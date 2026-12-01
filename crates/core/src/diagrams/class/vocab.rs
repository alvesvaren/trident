//! Every keyword and arrow of class content, with the docs the editor shows for it.
//! Adding a node kind, shape or arrow starts here.

use std::sync::LazyLock;

use crate::scene::{Head, Line, Outline, Tone};

/// Docs for one vocabulary entry: a one-line summary and an example.
#[derive(Debug, Clone, Copy)]
pub struct Doc {
    pub summary: &'static str,
    pub example: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NodeKind {
    Class,
    Interface,
    Enum,
    Struct,
    Record,
    Trait,
    Object,
    Node,
    Rectangle,
    Circle,
    Diamond,
    Triangle,
}

impl NodeKind {
    pub const ALL: [NodeKind; 12] = [
        NodeKind::Class,
        NodeKind::Interface,
        NodeKind::Enum,
        NodeKind::Struct,
        NodeKind::Record,
        NodeKind::Trait,
        NodeKind::Object,
        NodeKind::Node,
        NodeKind::Rectangle,
        NodeKind::Circle,
        NodeKind::Diamond,
        NodeKind::Triangle,
    ];

    pub fn keyword(self) -> &'static str {
        match self {
            NodeKind::Class => "class",
            NodeKind::Interface => "interface",
            NodeKind::Enum => "enum",
            NodeKind::Struct => "struct",
            NodeKind::Record => "record",
            NodeKind::Trait => "trait",
            NodeKind::Object => "object",
            NodeKind::Node => "node",
            NodeKind::Rectangle => "rectangle",
            NodeKind::Circle => "circle",
            NodeKind::Diamond => "diamond",
            NodeKind::Triangle => "triangle",
        }
    }

    pub fn from_keyword(word: &str) -> Option<NodeKind> {
        NodeKind::ALL.into_iter().find(|k| k.keyword() == word)
    }

    /// Shapes show one centred label. Class kinds show a stereotype, a title and members.
    pub fn is_shape(self) -> bool {
        matches!(self, NodeKind::Node | NodeKind::Rectangle | NodeKind::Circle | NodeKind::Diamond | NodeKind::Triangle)
    }

    pub fn outline(self) -> Outline {
        match self {
            NodeKind::Circle => Outline::Ellipse,
            NodeKind::Diamond => Outline::Diamond,
            NodeKind::Triangle => Outline::Triangle,
            NodeKind::Node | NodeKind::Rectangle => Outline::Rect { radius: 2.0 },
            _ => Outline::Rect { radius: 4.0 },
        }
    }

    pub fn tone(self) -> Tone {
        match self {
            NodeKind::Class => Tone::Class,
            NodeKind::Interface => Tone::Interface,
            NodeKind::Enum => Tone::Enum,
            NodeKind::Struct => Tone::Struct,
            NodeKind::Record => Tone::Record,
            NodeKind::Trait => Tone::Trait,
            NodeKind::Object => Tone::Object,
            _ => Tone::Shape,
        }
    }

    /// The «stereotype» a class kind shows above its title. Plain classes show none.
    pub fn stereotype(self) -> Option<&'static str> {
        match self {
            NodeKind::Class => None,
            k if k.is_shape() => None,
            k => Some(k.keyword()),
        }
    }

    pub fn doc(self) -> Doc {
        let (summary, example) = match self {
            NodeKind::Class => {
                ("A UML class: a title and an optional body of members.", "class Order {\n    + id: string\n    + total(): number\n}")
            }
            NodeKind::Interface => ("A UML interface, shown with «interface».", "interface Drawable {\n    + draw(): void\n}"),
            NodeKind::Enum => ("An enumeration, shown with «enum». List one value per line.", "enum Color {\n    Red\n    Green\n}"),
            NodeKind::Struct => ("A value type, shown with «struct».", "struct Point {\n    + x: number\n}"),
            NodeKind::Record => ("An immutable data type, shown with «record».", "record Pair"),
            NodeKind::Trait => ("A trait or mixin, shown with «trait».", "trait Show"),
            NodeKind::Object => ("A singleton object, shown with «object».", "object Registry"),
            NodeKind::Node => ("A plain box with a centred label.", "node Server"),
            NodeKind::Rectangle => ("A rectangle, for example an ER entity.", "rectangle Customer"),
            NodeKind::Circle => ("An ellipse, for example an ER attribute.", "circle Name"),
            NodeKind::Diamond => ("A diamond, for example an ER relationship.", "diamond Places"),
            NodeKind::Triangle => ("A triangle, for example an ER specialisation (IS-A).", "triangle IsA"),
        };
        Doc { summary, example }
    }
}

/// Words that may precede a node kind. Unknown words are still accepted and shown as stereotypes.
pub const MODIFIERS: &[(&str, Doc)] = &[
    ("abstract", Doc { summary: "Abstract class. The title renders in italics and «abstract» is shown.", example: "abstract class Shape" }),
    ("static", Doc { summary: "Static class, shown with «static».", example: "static class Config" }),
    ("sealed", Doc { summary: "Sealed class: cannot be extended outside its module.", example: "sealed class Result" }),
    ("final", Doc { summary: "Final class: cannot be extended.", example: "final class Leaf" }),
    ("weak", Doc { summary: "ER weak entity or relationship. Drawn with a double border.", example: "weak rectangle Dependent" }),
    ("identifying", Doc { summary: "ER identifying relationship. Drawn with a double border.", example: "identifying diamond Has" }),
];

pub fn has_double_border(modifiers: &[String]) -> bool {
    modifiers.iter().any(|m| m == "weak" || m == "identifying")
}

/// One relation kind, written in its canonical left-to-right form.
#[derive(Debug)]
pub struct ArrowDef {
    pub token: &'static str,
    pub name: &'static str,
    pub doc: Doc,
    pub line: Line,
    pub head: Head,
    /// Diamonds sit at the owner, which is the source of `*--` and `o--`.
    pub head_at_source: bool,
    /// The layout puts the target above the source (inheritance).
    pub target_is_parent: bool,
}

pub const ARROWS: &[ArrowDef] = &[
    ArrowDef {
        token: "-->",
        name: "association",
        doc: Doc { summary: "Association: the source knows about or uses the target.", example: "Order --> Customer" },
        line: Line::Solid,
        head: Head::Arrow,
        head_at_source: false,
        target_is_parent: false,
    },
    ArrowDef {
        token: "--)",
        name: "short association",
        doc: Doc { summary: "Association drawn with a rounded arrowhead.", example: "Client --) Server" },
        line: Line::Solid,
        head: Head::RoundedArrow,
        head_at_source: false,
        target_is_parent: false,
    },
    ArrowDef {
        token: "--|>",
        name: "inheritance",
        doc: Doc { summary: "Inheritance: the source extends the target.", example: "Dog --|> Animal" },
        line: Line::Solid,
        head: Head::Triangle,
        head_at_source: false,
        target_is_parent: true,
    },
    ArrowDef {
        token: "..|>",
        name: "realization",
        doc: Doc { summary: "Realization: the source implements the target interface.", example: "Circle ..|> Drawable" },
        line: Line::Dashed,
        head: Head::Triangle,
        head_at_source: false,
        target_is_parent: true,
    },
    ArrowDef {
        token: "..>",
        name: "dependency",
        doc: Doc { summary: "Dependency: the source depends on the target.", example: "Controller ..> Service" },
        line: Line::Dashed,
        head: Head::Arrow,
        head_at_source: false,
        target_is_parent: false,
    },
    ArrowDef {
        token: "*--",
        name: "composition",
        doc: Doc { summary: "Composition: the source owns the target, which cannot exist without it.", example: "Order *-- LineItem" },
        line: Line::Solid,
        head: Head::DiamondFilled,
        head_at_source: true,
        target_is_parent: false,
    },
    ArrowDef {
        token: "o--",
        name: "aggregation",
        doc: Doc { summary: "Aggregation: the source holds the target, which can exist on its own.", example: "Team o-- Player" },
        line: Line::Solid,
        head: Head::DiamondEmpty,
        head_at_source: true,
        target_is_parent: false,
    },
    ArrowDef {
        token: "---",
        name: "line",
        doc: Doc { summary: "A plain line with no direction, for example between ER shapes.", example: "Customer --- Places" },
        line: Line::Solid,
        head: Head::None,
        head_at_source: false,
        target_is_parent: false,
    },
    ArrowDef {
        token: "..",
        name: "dotted line",
        doc: Doc { summary: "A dashed line with no direction.", example: "Note .. Order" },
        line: Line::Dashed,
        head: Head::None,
        head_at_source: false,
        target_is_parent: false,
    },
];

/// A relation as written: a definition, possibly in its right-to-left form (`<--`, `--*`).
#[derive(Debug, Clone, Copy)]
pub struct Arrow {
    pub def: &'static ArrowDef,
    pub reversed: bool,
}

impl PartialEq for Arrow {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.def, other.def) && self.reversed == other.reversed
    }
}

impl Arrow {
    pub fn token(&self) -> &'static str {
        ARROW_TOKENS.iter().find(|(_, a)| a.def.token == self.def.token && a.reversed == self.reversed).unwrap().0
    }

    pub fn line(&self) -> Line {
        self.def.line
    }

    /// Heads at the `from` end and the `to` end.
    pub fn heads(&self) -> (Head, Head) {
        let (at_source, at_target) = if self.def.head_at_source { (self.def.head, Head::None) } else { (Head::None, self.def.head) };
        if self.reversed { (at_target, at_source) } else { (at_source, at_target) }
    }

    /// For inheritance-like arrows, whether `to` is the parent (`A --|> B`) or `from` is (`B <|-- A`).
    pub fn parent_is_target(&self) -> Option<bool> {
        self.def.target_is_parent.then_some(!self.reversed)
    }
}

/// Reverses a token for its right-to-left form: `-->` becomes `<--`, `*--` becomes `--*`.
fn reverse(token: &str) -> String {
    token
        .chars()
        .rev()
        .map(|c| match c {
            '>' => '<',
            '<' => '>',
            ')' => '(',
            '(' => ')',
            c => c,
        })
        .collect()
}

/// Every token with its arrow, longest first, so the parser can match greedily.
pub static ARROW_TOKENS: LazyLock<Vec<(&'static str, Arrow)>> = LazyLock::new(|| {
    let mut tokens: Vec<(&'static str, Arrow)> = Vec::new();
    for def in ARROWS {
        tokens.push((def.token, Arrow { def, reversed: false }));
        let back = reverse(def.token);
        if back != def.token {
            tokens.push((Box::leak(back.into_boxed_str()), Arrow { def, reversed: true }));
        }
    }
    tokens.sort_by_key(|(t, _)| std::cmp::Reverse(t.len()));
    tokens
});

pub fn arrow_from_token(token: &str) -> Option<Arrow> {
    ARROW_TOKENS.iter().find(|(t, _)| *t == token).map(|(_, a)| *a)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Algorithm {
    Organic,
    Grid,
}

impl Algorithm {
    pub const ALL: [Algorithm; 2] = [Algorithm::Organic, Algorithm::Grid];

    pub fn name(self) -> &'static str {
        match self {
            Algorithm::Organic => "organic",
            Algorithm::Grid => "grid",
        }
    }

    pub fn from_name(name: &str) -> Option<Algorithm> {
        Algorithm::ALL.into_iter().find(|a| a.name() == name)
    }

    pub fn doc(self) -> Doc {
        match self {
            Algorithm::Organic => Doc {
                summary: "Default. Keeps connected nodes close, avoids crossings, and fans leaf nodes out around their owner.",
                example: "@layout: organic",
            },
            Algorithm::Grid => Doc { summary: "Rows and columns in declaration order.", example: "@layout: grid" },
        }
    }
}

pub const GROUP_DOC: Doc = Doc {
    summary: "A group boxes related nodes together. Groups nest, and a name is optional. Use `@pos` inside to place it.",
    example: "group Model {\n    class Order\n    class Customer\n}",
};

pub const HEADER_DOC: Doc =
    Doc { summary: "Optional first line that marks the text as a class diagram. It is accepted and ignored.", example: "classDiagram" };

/// One `@name: value` directive and where it may be written.
#[derive(Debug)]
pub struct DirectiveDef {
    pub name: &'static str,
    pub doc: Doc,
    /// The whole line as a snippet, `@` included.
    pub snippet: &'static str,
    pub in_node: bool,
    pub in_group: bool,
    pub at_top: bool,
}

pub const DIRECTIVES: &[DirectiveDef] = &[
    DirectiveDef {
        name: "pos",
        doc: Doc {
            summary: "Pins the item at a point, relative to its parent group. Dragging on the canvas writes this for you.",
            example: "class A {\n    @pos: (40, 20)\n}",
        },
        snippet: "@pos: (${1:0}, ${2:0})",
        in_node: true,
        in_group: true,
        at_top: false,
    },
    DirectiveDef {
        name: "width",
        doc: Doc { summary: "Sets the width of a node in pixels. The default fits the text.", example: "class A {\n    @width: 200\n}" },
        snippet: "@width: ${1:200}",
        in_node: true,
        in_group: false,
        at_top: false,
    },
    DirectiveDef {
        name: "height",
        doc: Doc { summary: "Sets the height of a node in pixels. The default fits the text.", example: "class A {\n    @height: 120\n}" },
        snippet: "@height: ${1:120}",
        in_node: true,
        in_group: false,
        at_top: false,
    },
    DirectiveDef {
        name: "layout",
        doc: Doc { summary: "Chooses the layout algorithm for the whole file. Write it at the top level.", example: "@layout: organic" },
        snippet: "@layout: ${1|organic,grid|}",
        in_node: false,
        in_group: false,
        at_top: true,
    },
];

pub fn directive(name: &str) -> Option<&'static DirectiveDef> {
    DIRECTIVES.iter().find(|d| d.name == name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_snippet_offers_every_algorithm() {
        let snippet = directive("layout").unwrap().snippet;
        for a in Algorithm::ALL {
            assert!(snippet.contains(a.name()), "{snippet} lacks {}", a.name());
        }
    }
}
