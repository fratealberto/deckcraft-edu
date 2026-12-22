//! # templates — example diagrams to start from (UX31, D-084)
//!
//! Small diagrams, written for this project, showing the main kinds of each language the
//! Diagram pane offers. They are a guide for the author: choose one, then edit it. Grouped by
//! language (the pane's first level) and named by kind (its second level).
//!
//! ## Rust concepts used here
//! - `r#"…"#` raw strings keep the sources' quotes and backslashes as written.

/// One example diagram.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Template {
    /// The language, as the element's `language` (and the renderer's) names it.
    pub language: &'static str,
    /// What it shows, e.g. "Sequence".
    pub name: &'static str,
    pub source: &'static str,
}

const fn t(language: &'static str, name: &'static str, source: &'static str) -> Template {
    Template { language, name, source }
}

/// Every template, grouped by language in the order the pane lists them.
pub const TEMPLATES: &[Template] = &[
    t(
        "graphviz",
        "Directed graph",
        r#"digraph pipeline {
  rankdir=LR;
  node [shape=box, style=rounded];
  camera -> preprocess -> detect -> track;
  detect -> display [label="boxes"];
  track -> display;
}"#,
    ),
    t(
        "graphviz",
        "Undirected graph",
        r#"graph network {
  layout=neato;
  node [shape=circle];
  A -- B -- C -- A;
  C -- D;
  D -- E [style=dashed];
}"#,
    ),
    t(
        "graphviz",
        "Clusters",
        r#"digraph layers {
  compound=true;
  subgraph cluster_input { label="Input"; image; mask; }
  subgraph cluster_net { label="Network"; conv1 -> conv2 -> pool -> fc; }
  image -> conv1;
  mask -> conv1;
  fc -> output;
}"#,
    ),
    t(
        "graphviz",
        "Records (data structures)",
        r#"digraph list {
  node [shape=record];
  a [label="<v> 3 | <n> next"];
  b [label="<v> 7 | <n> next"];
  c [label="<v> 9 | <n> null"];
  a:n -> b:v;
  b:n -> c:v;
}"#,
    ),
    t(
        "graphviz",
        "State machine",
        r#"digraph fsm {
  rankdir=LR;
  node [shape=circle];
  start [shape=point];
  done [shape=doublecircle];
  start -> idle;
  idle -> running [label="start"];
  running -> paused [label="pause"];
  paused -> running [label="resume"];
  running -> done [label="finish"];
}"#,
    ),
    t(
        "plantuml",
        "Sequence",
        r#"@startuml
actor Student
participant "Web page" as Page
participant Server
Student -> Page: press Run
Page -> Server: POST /run
Server --> Page: output
Page --> Student: show the result
@enduml"#,
    ),
    t(
        "plantuml",
        "Class",
        r#"@startuml
abstract class Shape {
  +area(): float
}
class Circle {
  -radius: float
  +area(): float
}
class Rectangle {
  -width: float
  -height: float
  +area(): float
}
Shape <|-- Circle
Shape <|-- Rectangle
@enduml"#,
    ),
    t(
        "plantuml",
        "Activity",
        r#"@startuml
start
:read the image;
if (is it grey?) then (yes)
  :equalise the histogram;
else (no)
  :convert to grey;
endif
:find the edges;
stop
@enduml"#,
    ),
    t(
        "plantuml",
        "State",
        r#"@startuml
[*] --> Idle
Idle --> Running : start
Running --> Paused : pause
Paused --> Running : resume
Running --> [*] : finish
@enduml"#,
    ),
    t(
        "plantuml",
        "Use case",
        r#"@startuml
left to right direction
actor Teacher
actor Student
rectangle Course {
  Teacher -- (prepare a lesson)
  Teacher -- (run the code)
  Student -- (read the notes)
  Student -- (run the code)
}
@enduml"#,
    ),
    t(
        "plantuml",
        "Component",
        r#"@startuml
package "Desktop app" {
  [Editor] --> [Runner]
  [Editor] --> [Renderer]
}
[Runner] --> [Python]
[Renderer] ..> [Diagram tool] : source
@enduml"#,
    ),
    t(
        "mermaid",
        "Flowchart",
        r#"flowchart LR
  A[Read data] --> B{Clean?}
  B -- yes --> C[Train]
  B -- no --> D[Fix the data] --> B
  C --> E[(Model)]"#,
    ),
    t(
        "mermaid",
        "Sequence",
        r#"sequenceDiagram
  participant S as Student
  participant P as Program
  S->>P: input()
  P-->>S: prompt
  S->>P: 42
  P-->>S: result"#,
    ),
    t(
        "mermaid",
        "Class",
        r#"classDiagram
  class Sensor {
    +read() float
  }
  class Camera {
    +frame() Image
  }
  Sensor <|-- Camera"#,
    ),
    t(
        "mermaid",
        "State",
        r#"stateDiagram-v2
  [*] --> Idle
  Idle --> Running: start
  Running --> Idle: stop
  Running --> [*]: done"#,
    ),
    t(
        "mermaid",
        "Entity relationship",
        r#"erDiagram
  COURSE ||--o{ LESSON : has
  LESSON ||--o{ EXAMPLE : uses
  STUDENT }o--o{ COURSE : attends"#,
    ),
    t(
        "mermaid",
        "Gantt",
        r#"gantt
  title Course plan
  dateFormat YYYY-MM-DD
  section Basics
  Python        :a1, 2027-01-10, 7d
  NumPy         :after a1, 5d
  section Vision
  Filters       :2027-01-24, 7d"#,
    ),
    t(
        "mermaid",
        "Pie",
        r#"pie title Time spent
  "Theory" : 40
  "Exercises" : 45
  "Questions" : 15"#,
    ),
    t(
        "mermaid",
        "Mind map",
        r#"mindmap
  root((Vision))
    Images
      Colour
      Filters
    Features
      Corners
      Descriptors"#,
    ),
    t(
        "d2",
        "Connections",
        r#"camera: Camera
model: Model {shape: hexagon}
screen: Screen
camera -> model: frames
model -> screen: boxes"#,
    ),
    t(
        "nomnoml",
        "Class",
        r#"[Shape|+area(): float]
[Circle|-radius: float]
[Shape]<:-[Circle]"#,
    ),
    t(
        "pikchr",
        "Boxes and arrows",
        r#"box "Input" fit
arrow
box "Process" fit
arrow
box "Output" fit"#,
    ),
    t(
        "svgbob",
        "ASCII drawing",
        r#"  +-------+     +---------+
  | input |---->| process |----> output
  +-------+     +---------+"#,
    ),
    t(
        "wavedrom",
        "Timing",
        r#"{ "signal": [
  { "name": "clk",  "wave": "p......" },
  { "name": "data", "wave": "x.34.5x", "data": ["a", "b", "c"] },
  { "name": "ready", "wave": "0.1..0." }
] }"#,
    ),
    t(
        "blockdiag",
        "Blocks",
        r#"blockdiag {
  read -> filter -> detect;
  filter -> save;
}"#,
    ),
    t(
        "seqdiag",
        "Sequence",
        r#"seqdiag {
  browser -> server [label = "GET /"];
  browser <- server [label = "page"];
}"#,
    ),
    t(
        "erd",
        "Entities",
        r#"[Course]
*id
title

[Lesson]
*id
+course_id
title

Course 1--* Lesson"#,
    ),
    t(
        "dbml",
        "Tables",
        r#"Table course {
  id int [pk]
  title varchar
}

Table lesson {
  id int [pk]
  course_id int [ref: > course.id]
  title varchar
}"#,
    ),
];

/// The languages that have templates, in order, each once.
pub fn languages() -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    for t in TEMPLATES {
        if !out.contains(&t.language) {
            out.push(t.language);
        }
    }
    out
}

/// The templates of `language`, in order.
pub fn of(language: &str) -> impl Iterator<Item = &'static Template> + '_ {
    TEMPLATES.iter().filter(move |t| t.language == language)
}

/// The template `name` of `language`.
pub fn find(language: &str, name: &str) -> Option<&'static Template> {
    of(language).find(|t| t.name == name)
}

/// Whether `source` is a template's own text (so replacing it loses nothing typed).
pub fn is_template(source: &str) -> bool {
    TEMPLATES.iter().any(|t| t.source.trim() == source.trim())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_example_is_found_by_its_language_and_name() {
        for t in TEMPLATES {
            assert_eq!(find(t.language, t.name), Some(t), "{} {} is shadowed by another of the same name", t.language, t.name);
            assert!(is_template(&format!("\n{}\n", t.source)));
        }
        assert!(!is_template("digraph { mine -> yours }"));
    }
}
