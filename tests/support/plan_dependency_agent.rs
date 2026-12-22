use std::io::Read;

fn main() {
    let mode = std::env::args().nth(1).unwrap();
    let mut prompt = String::new();
    std::io::stdin().read_to_string(&mut prompt).unwrap();
    let corrected = prompt.contains("The previous plan failed validation:") && mode != "still-bad";
    let dep = match (mode.as_str(), corrected) {
        ("later", false) => "docs",
        ("cycle", false) => "base",
        ("unknown" | "single" | "still-bad", false) => "missing",
        _ => "",
    };
    let task = |id: &str, dep: &str| {
        let deps = if dep.is_empty() { String::new() } else { format!("\"{dep}\"") };
        format!(r#"{{"id":"{id}","agent":"mock","prompt":"Implement {id}","paths":["{id}.txt"],"depends_on":[{deps}],"test_command":["git","diff","--check"]}}"#)
    };
    let base = task("base", if mode == "cycle" { "design" } else { "" });
    let design = task("design", dep);
    let docs = task("docs", if mode == "earlier" { "design" } else { "" });
    let result = if mode == "single" {
        format!(r#"{{"tasks":[{base},{design}]}}"#)
    } else {
        format!(r#"{{"analysis":"Read the project.","phases":[{{"id":"01-plan","name":"Plan","tasks":[{base},{design}]}},{{"id":"02-docs","name":"Docs","tasks":[{docs}]}}]}}"#)
    };
    println!(r#"{{"type":"result","payload":{result}}}"#);
}
