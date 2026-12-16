//! `read --outline/--symbol/--at`, `symbol --body` and `refs` for C#, Kotlin, Swift, SQL and
//! CSS/SCSS.
use assert_cmd::cargo::cargo_bin_cmd;
use std::{fs, path::Path};
use tempfile::tempdir;

fn run(dir: &Path, args: &[&str]) -> (i32, String) {
    let output = cargo_bin_cmd!("bykit")
        .current_dir(dir)
        .env("LOCALAPPDATA", dir.join("state"))
        .env("XDG_STATE_HOME", dir.join("state"))
        .args(args)
        .output()
        .unwrap();
    (
        output.status.code().unwrap_or(-1),
        format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        ),
    )
}

/// The output of a call that has to succeed.
fn ok(dir: &Path, args: &[&str]) -> String {
    let (code, out) = run(dir, args);
    assert_eq!(code, 0, "{args:?}\n{out}");
    out
}

/// The line numbers that a numbered listing shows.
fn numbers(out: &str) -> Vec<usize> {
    out.lines()
        .filter_map(|line| line.split_once(": ").and_then(|(n, _)| n.parse().ok()))
        .collect()
}

fn range(first: usize, last: usize) -> Vec<usize> {
    (first..=last).collect()
}

const CS: &str = r#"using System;
using System.Threading.Tasks;

namespace Shop.Orders
{
    /// <summary>Stores orders.</summary>
    [Serializable]
    public sealed class OrderStore<T> : IStore where T : class
    {
        private readonly int _count;

        public string Name { get; set; } = "orders {";

        public OrderStore(int count)
        {
            _count = count;
        }

        public async Task<T> LoadAsync<TKey>(TKey key) where TKey : notnull
        {
            var text = $"{key} }} {(key == null ? "}" : "{")}";
            await Task.Delay(1);
            return default;
        }

        public int Count => _count;

        public override string ToString() => $"Store {Name}";
    }

    public interface IStore
    {
        int Count { get; }
    }

    public record Order(int Id, decimal Total);

    public enum Status { Open, Closed }

    public struct Money
    {
        public decimal Amount;
    }
}
"#;

const CS_USE: &str = "namespace Shop;\n\npublic class Checkout\n{\n    public async Task Run(OrderStore<Order> store)\n    {\n        await store.LoadAsync(1);\n    }\n}\n";

#[test]
fn csharp_outline_symbol_at_body_and_refs() {
    let dir = tempdir().unwrap();
    fs::write(dir.path().join("OrderStore.cs"), CS).unwrap();
    fs::write(dir.path().join("Checkout.cs"), CS_USE).unwrap();
    let outline = ok(dir.path(), &["read", "OrderStore.cs", "--outline"]);
    assert_eq!(
        outline.trim_end(),
        "4: namespace Shop.Orders
 8: public sealed class OrderStore<T> : IStore where T : class
  12: public string Name { get; set; } = \"orders {\"
  14: public OrderStore(int count)
  19: public async Task<T> LoadAsync<TKey>(TKey key) where TKey : notnull
  26: public int Count => _count
  28: public override string ToString() => $\"Store {Name}\"
 31: public interface IStore
  33: int Count { get; }
 36: public record Order(int Id, decimal Total)
 38: public enum Status { Open, Closed }
 40: public struct Money"
    );
    // The class with its doc comment and attribute, up to its brace.
    let class = ok(
        dir.path(),
        &[
            "read",
            "OrderStore.cs",
            "--line-numbers",
            "--symbol",
            "OrderStore",
        ],
    );
    assert_eq!(numbers(&class), range(6, 29));
    let ctor = ok(
        dir.path(),
        &[
            "read",
            "OrderStore.cs",
            "--line-numbers",
            "--symbol",
            "OrderStore.OrderStore",
        ],
    );
    assert_eq!(numbers(&ctor), range(14, 17));
    let method = ok(
        dir.path(),
        &[
            "read",
            "OrderStore.cs",
            "--line-numbers",
            "--symbol",
            "LoadAsync",
        ],
    );
    assert_eq!(numbers(&method), range(19, 24));
    let property = ok(
        dir.path(),
        &[
            "read",
            "OrderStore.cs",
            "--line-numbers",
            "--symbol",
            "Name",
        ],
    );
    assert_eq!(numbers(&property), vec![12]);
    // `Count` is in the class and in the interface.
    let (code, out) = run(
        dir.path(),
        &[
            "read",
            "OrderStore.cs",
            "--line-numbers",
            "--symbol",
            "Count",
        ],
    );
    assert_eq!(code, 2, "{out}");
    assert!(
        out.contains("Shop.Orders.OrderStore.Count") && out.contains("Shop.Orders.IStore.Count"),
        "{out}"
    );
    let at = ok(
        dir.path(),
        &["read", "OrderStore.cs", "--line-numbers", "--at", "21"],
    );
    assert_eq!(numbers(&at), range(19, 24));
    let at = ok(
        dir.path(),
        &["read", "OrderStore.cs", "--line-numbers", "--at", "41"],
    );
    assert_eq!(numbers(&at), range(40, 43));
    let body = ok(dir.path(), &["symbol", "ToString", ".", "--body"]);
    assert!(
        body.contains("OrderStore.cs:28-28 Shop.Orders.OrderStore.ToString"),
        "{body}"
    );
    assert!(
        body.contains("28:         public override string ToString()"),
        "{body}"
    );
    let body = ok(dir.path(), &["symbol", "Checkout.Run", ".", "--body"]);
    assert!(body.contains("Checkout.cs:5-8 Shop.Checkout.Run"), "{body}");
    let refs = ok(dir.path(), &["refs", "LoadAsync", "."]);
    assert!(refs.contains("declarations (1)"), "{refs}");
    assert!(refs.contains("OrderStore.cs:19"), "{refs}");
    assert!(refs.contains("references (1 in 1 file)"), "{refs}");
    assert!(refs.contains("7: await store.LoadAsync(1);"), "{refs}");
}

const KT: &str = r#"package shop

import kotlin.math.*

/** A user. */
@Serializable
data class User(
    val id: Int,
    val name: String = "}",
) : Entity() {
    companion object {
        const val MAX = 10
        fun create(): User = User(1, "a")
    }

    override fun toString() = "User(${'$'}id ${name.let { "{$it}" }})"
}

sealed class Shape {
    object Empty : Shape()
    data class Circle(val r: Double) : Shape()
}

enum class Color { RED, GREEN; fun next() = RED }

interface Repo<T> {
    suspend fun load(id: Int): T
}

fun <T> List<T>.second(): T = this[1]

suspend fun fetch(
    url: String,
): String {
    return url
}

typealias Names = List<String>

val greeting: String
    get() = "hi"
"#;

#[test]
fn kotlin_outline_symbol_at_body_and_refs() {
    let dir = tempdir().unwrap();
    fs::write(dir.path().join("Model.kt"), KT).unwrap();
    fs::write(
        dir.path().join("build.gradle.kts"),
        "plugins {\n    kotlin(\"jvm\")\n}\nfun helper() = fetch(\"x\")\n",
    )
    .unwrap();
    let outline = ok(dir.path(), &["read", "Model.kt", "--outline"]);
    assert_eq!(
        outline.trim_end(),
        "7: data class User(
 11: companion object
  12: const val MAX = 10
  13: fun create(): User = User(1, \"a\")
 16: override fun toString() = \"User(${'$'}id ${name.let { \"{$it}\" }})\"
19: sealed class Shape
 20: object Empty : Shape()
 21: data class Circle(val r: Double) : Shape()
24: enum class Color { RED, GREEN; fun next() = RED }
 24: enum class Color { RED, GREEN; fun next() = RED }
26: interface Repo<T>
 27: suspend fun load(id: Int): T
30: fun <T> List<T>.second(): T = this[1]
32: suspend fun fetch(
38: typealias Names = List<String>
40: val greeting: String"
    );
    let user = ok(
        dir.path(),
        &["read", "Model.kt", "--line-numbers", "--symbol", "User"],
    );
    assert_eq!(numbers(&user), range(5, 17));
    let companion = ok(
        dir.path(),
        &[
            "read",
            "Model.kt",
            "--line-numbers",
            "--symbol",
            "User.Companion",
        ],
    );
    assert_eq!(numbers(&companion), range(11, 14));
    let create = ok(
        dir.path(),
        &["read", "Model.kt", "--line-numbers", "--symbol", "create"],
    );
    assert_eq!(numbers(&create), vec![13]);
    let fetch = ok(
        dir.path(),
        &["read", "Model.kt", "--line-numbers", "--symbol", "fetch"],
    );
    assert_eq!(numbers(&fetch), range(32, 36));
    let second = ok(
        dir.path(),
        &[
            "read",
            "Model.kt",
            "--line-numbers",
            "--symbol",
            "List.second",
        ],
    );
    assert_eq!(numbers(&second), vec![30]);
    let greeting = ok(
        dir.path(),
        &["read", "Model.kt", "--line-numbers", "--symbol", "greeting"],
    );
    assert_eq!(numbers(&greeting), range(40, 41));
    let at = ok(
        dir.path(),
        &["read", "Model.kt", "--line-numbers", "--at", "35"],
    );
    assert_eq!(numbers(&at), range(32, 36));
    let at = ok(
        dir.path(),
        &["read", "Model.kt", "--line-numbers", "--at", "12"],
    );
    assert_eq!(numbers(&at), vec![12]);
    let body = ok(dir.path(), &["symbol", "Shape.Circle", ".", "--body"]);
    assert!(body.contains("Model.kt:21-21 Shape.Circle"), "{body}");
    let body = ok(dir.path(), &["symbol", "helper", ".", "--body"]);
    assert!(body.contains("build.gradle.kts:4-4 helper"), "{body}");
    let refs = ok(dir.path(), &["refs", "fetch", "."]);
    assert!(refs.contains("declarations (1)"), "{refs}");
    assert!(refs.contains("Model.kt:32  suspend fun fetch("), "{refs}");
    assert!(refs.contains("4: fun helper() = fetch(\"x\")"), "{refs}");
}

const SWIFT: &str = r##"import Foundation

/// Something with an area.
@MainActor
public protocol Shape {
    var area: Double { get }
    func scaled(by factor: Double) -> Self
}

struct Circle: Shape {
    let radius: Double
    var area: Double { .pi * radius * radius }

    init(radius: Double) {
        self.radius = radius
    }

    func scaled(by factor: Double) -> Circle {
        let label = "r: \(radius) } \("{")"
        let raw = #"a "quoted" } "#
        return Circle(radius: radius * factor)
    }
}

#if DEBUG
extension Circle: CustomStringConvertible {
    public var description: String {
        """
        circle }
        """
    }
}
#endif

actor Cache<Key: Hashable> {
    private(set) var items: [Key: Int] = [:]

    func load<T: Decodable>(_ key: Key) async throws -> T {
        fatalError()
    }
}

enum Direction { case north, south }

typealias Callback = (Int) -> Void
"##;

#[test]
fn swift_outline_symbol_at_body_and_refs() {
    let dir = tempdir().unwrap();
    fs::write(dir.path().join("Shapes.swift"), SWIFT).unwrap();
    fs::write(
        dir.path().join("Use.swift"),
        "let c = Circle(radius: 1).scaled(by: 2)\n",
    )
    .unwrap();
    let outline = ok(dir.path(), &["read", "Shapes.swift", "--outline"]);
    assert_eq!(
        outline.trim_end(),
        "5: public protocol Shape
 6: var area: Double { get }
 7: func scaled(by factor: Double) -> Self
10: struct Circle: Shape
 11: let radius: Double
 12: var area: Double { .pi * radius * radius }
 14: init(radius: Double)
 18: func scaled(by factor: Double) -> Circle
26: extension Circle: CustomStringConvertible
 27: public var description: String
35: actor Cache<Key: Hashable>
 36: private(set) var items: [Key: Int] = [:]
 38: func load<T: Decodable>(_ key: Key) async throws -> T
43: enum Direction { case north, south }
45: typealias Callback = (Int) -> Void"
    );
    let shape = ok(
        dir.path(),
        &[
            "read",
            "Shapes.swift",
            "--line-numbers",
            "--symbol",
            "Shape",
        ],
    );
    assert_eq!(numbers(&shape), range(3, 8));
    let scaled = ok(
        dir.path(),
        &[
            "read",
            "Shapes.swift",
            "--line-numbers",
            "--symbol",
            "Circle.scaled",
        ],
    );
    assert_eq!(numbers(&scaled), range(18, 22));
    let init = ok(
        dir.path(),
        &["read", "Shapes.swift", "--line-numbers", "--symbol", "init"],
    );
    assert_eq!(numbers(&init), range(14, 16));
    let description = ok(
        dir.path(),
        &[
            "read",
            "Shapes.swift",
            "--line-numbers",
            "--symbol",
            "description",
        ],
    );
    assert_eq!(numbers(&description), range(27, 31));
    // The struct and its extension share the name; bare `--symbol Circle` prefers the struct
    // and notes the extension, while `Circle#2` still selects the extension directly.
    let circle = ok(
        dir.path(),
        &[
            "read",
            "Shapes.swift",
            "--line-numbers",
            "--symbol",
            "Circle",
        ],
    );
    assert_eq!(numbers(&circle), range(10, 23));
    assert!(
        circle.contains("also extension at L26 (Circle#2)"),
        "{circle}"
    );
    let extension = ok(
        dir.path(),
        &[
            "read",
            "Shapes.swift",
            "--line-numbers",
            "--symbol",
            "Circle#2",
        ],
    );
    assert_eq!(numbers(&extension), range(26, 32));
    let at = ok(
        dir.path(),
        &["read", "Shapes.swift", "--line-numbers", "--at", "39"],
    );
    assert_eq!(numbers(&at), range(38, 40));
    let body = ok(dir.path(), &["symbol", "Cache", ".", "--body"]);
    assert!(body.contains("Shapes.swift:35-41 Cache"), "{body}");
    assert!(body.contains("41: }"), "{body}");
    let refs = ok(dir.path(), &["refs", "scaled", "."]);
    assert!(refs.contains("declarations (2)"), "{refs}");
    assert!(
        refs.contains("1: let c = Circle(radius: 1).scaled(by: 2)"),
        "{refs}"
    );
}

const SQL: &str = r#"-- Schema
CREATE TABLE IF NOT EXISTS public.users (
    id serial PRIMARY KEY,
    note text DEFAULT 'a; b'
);

create or replace view active_users as
  select * from users where active;

CREATE MATERIALIZED VIEW user_stats AS SELECT count(*) FROM users;

CREATE OR REPLACE FUNCTION add_points(a int, b int) RETURNS int AS $$
BEGIN
  RETURN a + b;
END;
$$ LANGUAGE plpgsql;

CREATE TRIGGER users_audit AFTER INSERT ON users
FOR EACH ROW
BEGIN
  INSERT INTO audit VALUES (NEW.id);
END;

CREATE UNIQUE INDEX idx_users_note ON users (note);
CREATE TYPE mood AS ENUM ('sad', 'ok');
INSERT INTO users (note) VALUES ('x');

DELIMITER $$
CREATE PROCEDURE reset_users()
BEGIN
  DELETE FROM users;
END$$
DELIMITER ;
"#;

#[test]
fn sql_outline_symbol_at_body_and_refs() {
    let dir = tempdir().unwrap();
    fs::write(dir.path().join("schema.sql"), SQL).unwrap();
    fs::write(
        dir.path().join("seed.sql"),
        "INSERT INTO users VALUES (2);\n",
    )
    .unwrap();
    let outline = ok(dir.path(), &["read", "schema.sql", "--outline"]);
    assert_eq!(
        outline.trim_end(),
        "2: CREATE TABLE IF NOT EXISTS public.users (
7: create or replace view active_users as
10: CREATE MATERIALIZED VIEW user_stats AS SELECT count(*) FROM users
12: CREATE OR REPLACE FUNCTION add_points(a int, b int) RETURNS int AS $$
18: CREATE TRIGGER users_audit AFTER INSERT ON users
24: CREATE UNIQUE INDEX idx_users_note ON users (note)
25: CREATE TYPE mood AS ENUM ('sad', 'ok')
29: CREATE PROCEDURE reset_users()"
    );
    let table = ok(
        dir.path(),
        &["read", "schema.sql", "--line-numbers", "--symbol", "users"],
    );
    assert_eq!(numbers(&table), range(2, 5));
    let table = ok(
        dir.path(),
        &[
            "read",
            "schema.sql",
            "--line-numbers",
            "--symbol",
            "public.users",
        ],
    );
    assert_eq!(numbers(&table), range(2, 5));
    let function = ok(
        dir.path(),
        &[
            "read",
            "schema.sql",
            "--line-numbers",
            "--symbol",
            "add_points",
        ],
    );
    assert_eq!(numbers(&function), range(12, 16));
    let trigger = ok(
        dir.path(),
        &[
            "read",
            "schema.sql",
            "--line-numbers",
            "--symbol",
            "users_audit",
        ],
    );
    assert_eq!(numbers(&trigger), range(18, 22));
    let procedure = ok(
        dir.path(),
        &[
            "read",
            "schema.sql",
            "--line-numbers",
            "--symbol",
            "reset_users",
        ],
    );
    assert_eq!(numbers(&procedure), range(29, 32));
    let at = ok(
        dir.path(),
        &["read", "schema.sql", "--line-numbers", "--at", "14"],
    );
    assert_eq!(numbers(&at), range(12, 16));
    let (code, out) = run(
        dir.path(),
        &["read", "schema.sql", "--line-numbers", "--at", "26"],
    );
    assert_eq!(code, 2, "{out}");
    let body = ok(dir.path(), &["symbol", "active_users", ".", "--body"]);
    assert!(body.contains("schema.sql:7-8 active_users"), "{body}");
    assert!(
        body.contains("8:   select * from users where active;"),
        "{body}"
    );
    let refs = ok(dir.path(), &["refs", "users", "."]);
    assert!(refs.contains("declarations (1)"), "{refs}");
    assert!(
        refs.contains("schema.sql:2  CREATE TABLE IF NOT EXISTS public.users (  (public.users)"),
        "{refs}"
    );
    assert!(refs.contains("1: INSERT INTO users VALUES (2);"), "{refs}");
    assert!(
        refs.contains("8: select * from users where active;"),
        "{refs}"
    );
}

const CSS: &str = r#"@import url("base.css");

:root {
  --brand: #333;
}

.btn, .btn-primary:hover {
  color: var(--brand);
  background: url(//cdn.example.com/a.png);
}

@media (max-width: 600px) {
  .btn { display: none; }
  @supports (display: grid) {
    .grid { display: grid; }
  }
}

@layer base {
  a[href^="http://"] { color: red; }
}

@keyframes spin {
  from { transform: rotate(0); }
  to { transform: rotate(360deg); }
}
"#;

const SCSS: &str = r#"@use "sass:math";

$primary: #333;

@mixin button($size: 1rem) {
  padding: $size;
  &:hover { color: $primary; }
}

@function double($x) {
  @return $x * 2;
}

// a comment with { a brace
.card {
  @include button(2rem);
  .title { margin: #{double(2)}px; }
}

@if $primary { .never { color: red; } }
"#;

#[test]
fn css_outline_symbol_at_body_and_refs() {
    let dir = tempdir().unwrap();
    fs::write(dir.path().join("site.css"), CSS).unwrap();
    fs::write(
        dir.path().join("page.html"),
        "<a class=\"btn\">x</a>\n<b class=\"btn-x\">y</b>\n",
    )
    .unwrap();
    let outline = ok(dir.path(), &["read", "site.css", "--outline"]);
    assert_eq!(
        outline.trim_end(),
        "3: :root
7: .btn, .btn-primary:hover
12: @media (max-width: 600px)
 13: .btn { display: none; }
 14: @supports (display: grid)
  15: .grid { display: grid; }
19: @layer base
 20: a[href^=\"http://\"] { color: red; }
23: @keyframes spin"
    );
    let rule = ok(
        dir.path(),
        &[
            "read",
            "site.css",
            "--line-numbers",
            "--symbol",
            ".btn-primary:hover",
        ],
    );
    assert_eq!(numbers(&rule), range(7, 10));
    // The top-level rule wins over the one in `@media`.
    let rule = ok(
        dir.path(),
        &["read", "site.css", "--line-numbers", "--symbol", ".btn"],
    );
    assert_eq!(numbers(&rule), range(7, 10));
    let media = ok(
        dir.path(),
        &["read", "site.css", "--line-numbers", "--symbol", "@media"],
    );
    assert_eq!(numbers(&media), range(12, 17));
    let keyframes = ok(
        dir.path(),
        &["read", "site.css", "--line-numbers", "--symbol", "spin"],
    );
    assert_eq!(numbers(&keyframes), range(23, 26));
    let keyframes = ok(
        dir.path(),
        &[
            "read",
            "site.css",
            "--line-numbers",
            "--symbol",
            "@keyframes spin",
        ],
    );
    assert_eq!(numbers(&keyframes), range(23, 26));
    let at = ok(
        dir.path(),
        &["read", "site.css", "--line-numbers", "--at", "15"],
    );
    assert_eq!(numbers(&at), vec![15]);
    let at = ok(
        dir.path(),
        &["read", "site.css", "--line-numbers", "--at", "24"],
    );
    assert_eq!(numbers(&at), range(23, 26));
    let body = ok(dir.path(), &["symbol", "@layer base", ".", "--body"]);
    assert!(body.contains("site.css:19-21 @layer base"), "{body}");
    let refs = ok(dir.path(), &["refs", ".btn", "."]);
    assert!(refs.contains("declarations (2)"), "{refs}");
    assert!(refs.contains("1: <a class=\"btn\">x</a>"), "{refs}");
    assert!(!refs.contains("btn-x"), "{refs}");
}

#[test]
fn scss_outline_symbol_at_body_and_refs() {
    let dir = tempdir().unwrap();
    fs::write(dir.path().join("theme.scss"), SCSS).unwrap();
    fs::write(
        dir.path().join("app.scss"),
        ".app { @include button; color: $primary; }\n",
    )
    .unwrap();
    let outline = ok(dir.path(), &["read", "theme.scss", "--outline"]);
    assert_eq!(
        outline.trim_end(),
        "3: $primary: #333
5: @mixin button($size: 1rem)
10: @function double($x)
15: .card"
    );
    let mixin = ok(
        dir.path(),
        &["read", "theme.scss", "--line-numbers", "--symbol", "button"],
    );
    assert_eq!(numbers(&mixin), range(5, 8));
    let function = ok(
        dir.path(),
        &[
            "read",
            "theme.scss",
            "--line-numbers",
            "--symbol",
            "@function double",
        ],
    );
    assert_eq!(numbers(&function), range(10, 12));
    let card = ok(
        dir.path(),
        &["read", "theme.scss", "--line-numbers", "--symbol", ".card"],
    );
    assert_eq!(numbers(&card), range(15, 18));
    let at = ok(
        dir.path(),
        &["read", "theme.scss", "--line-numbers", "--at", "17"],
    );
    assert_eq!(numbers(&at), range(15, 18));
    let body = ok(dir.path(), &["symbol", "$primary", ".", "--body"]);
    assert!(body.contains("theme.scss:3-3 $primary"), "{body}");
    let refs = ok(dir.path(), &["refs", "button", "."]);
    assert!(refs.contains("declarations (1)"), "{refs}");
    assert!(refs.contains("theme.scss:5"), "{refs}");
    assert!(
        refs.contains("1: .app { @include button; color: $primary; }"),
        "{refs}"
    );
    assert!(refs.contains("16: @include button(2rem);"), "{refs}");
}
