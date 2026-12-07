use serde_json::Value;
use std::{fs, process::Command};
use tempfile::{tempdir, TempDir};

struct Project(TempDir);

impl Project {
    fn new() -> Self {
        Self(tempdir().unwrap())
    }

    fn write(&self, file: &str, source: &str) {
        let path = self.0.path().join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, source).unwrap();
    }

    fn command(&self, args: &[&str]) -> std::process::Output {
        let home = tempdir().unwrap();
        Command::new(env!("CARGO_BIN_EXE_bykit"))
            .current_dir(self.0.path())
            .env("BYKIT_STATS", "off")
            .env("HOME", home.path())
            .env("USERPROFILE", home.path())
            .args(["deps"])
            .args(args)
            .output()
            .unwrap()
    }

    fn deps(&self, args: &[&str]) -> String {
        let result = self.command(args);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        String::from_utf8(result.stdout).unwrap()
    }
}

#[test]
fn javascript_is_sorted_deduplicated_and_scoped_to_unignored_importers() {
    let project = Project::new();
    project.write(".gitignore", "scan/ignored.ts\n");
    project.write("scan/main.ts", "import { a } from './a.js';\nexport * from './dir';\nrequire('./a');\nrequire('../missing');\nimport 'external';");
    project.write("scan/a.ts", "export const a = 1;");
    project.write("scan/dir/index.jsx", "");
    project.write("scan/z.cjs", "require('./main');");
    project.write("scan/b.tsx", "export { a } from './main.ts';");
    project.write("scan/ignored.ts", "import './main';");
    project.write("outside.ts", "import './scan/main';");
    project.write("transitive.ts", "import './scan/z';");

    assert_eq!(
        project.deps(&["scan/main.ts", "scan"]),
        "imports (2)\n  scan/a.ts\n  scan/dir/index.jsx\nimported by (2)\n  scan/b.tsx\n  scan/z.cjs\nunresolved (1)\n  ../missing\n",
    );
    assert!(project
        .deps(&["scan/main.ts"])
        .contains("imported by (3)\n  outside.ts"));
}

#[test]
fn rust_links_module_declarations_and_qualified_uses() {
    let project = Project::new();
    project.write("src/lib.rs", "mod branch;\nmod missing;");
    project.write("src/branch.rs", "mod leaf; use crate::shared::Item;");
    project.write("src/branch/leaf.rs", "use super::{Item, leaf::Value};");
    project.write("src/shared/mod.rs", "pub struct Item;");
    assert_eq!(
        project.deps(&["src/branch.rs"]),
        "imports (2)\n  src/branch/leaf.rs\n  src/shared/mod.rs\nimported by (2)\n  src/branch/leaf.rs\n  src/lib.rs\n",
    );
}

#[test]
fn python_resolves_relative_and_absolute_modules() {
    let project = Project::new();
    project.write("pkg/main.py", "'''\nimport fake\n'''\nfrom . import helper as h\nfrom ..shared import Item\nfrom .missing import Item\nimport sibling as s, external\n");
    project.write("pkg/helper.py", "from .main import Item");
    project.write("shared.py", "");
    project.write("sibling.py", "import pkg.main");
    project.write("fake.py", "");
    assert_eq!(
        project.deps(&["pkg/main.py"]),
        "imports (3)\n  pkg/helper.py\n  shared.py\n  sibling.py\nimported by (2)\n  pkg/helper.py\n  sibling.py\nunresolved (1)\n  .missing\n",
    );
}

#[test]
fn go_resolves_local_packages_and_import_blocks() {
    let project = Project::new();
    project.write("go.mod", "module example.org/demo\n");
    project.write(
        "cmd/main.go",
        "package main\nimport (\n alias \"example.org/demo/lib\"\n \"fmt\"\n \"../util\"\n)",
    );
    project.write(
        "lib/lib.go",
        "package lib\nimport \"example.org/demo/util\"",
    );
    project.write("lib/more.go", "package lib");
    project.write("lib/lib_test.go", "package lib");
    project.write("util/util.go", "package util");
    assert_eq!(
        project.deps(&["cmd/main.go"]),
        "imports (3)\n  lib/lib.go\n  lib/more.go\n  util/util.go\nimported by (0)\n",
    );
    assert!(project
        .deps(&["util/util.go"])
        .ends_with("imported by (2)\n  cmd/main.go\n  lib/lib.go\n"));
}

#[test]
fn missing_file_and_global_paging_options() {
    let project = Project::new();
    assert_eq!(project.command(&["missing.ts"]).status.code(), Some(2));
    project.write("main.ts", "");
    for index in 0..25 {
        project.write(&format!("importer-{index:02}.ts"), "import './main';");
    }
    let paged = project.deps(&["main.ts", "--json", "--budget", "160", "--page", "2"]);
    assert!(paged.trim_end().chars().count() < 160);
    let json: Value = serde_json::from_str(&paged).unwrap();
    assert_eq!(json["page"], 2);
    assert!(json["pages"].as_u64().unwrap() > 2);
    let all = project.deps(&["main.ts", "--json", "--budget", "160", "--all"]);
    let json: Value = serde_json::from_str(&all).unwrap();
    assert_eq!(json["page"], "all");
    let output = json["output"].as_str().unwrap();
    assert!(output.contains("imported by (25)"));
    assert!(output.ends_with("importer-24.ts"));
}

#[test]
fn javascript_resolves_tsconfig_aliases_and_dynamic_imports() {
    let project = Project::new();
    project.write(
        "web/tsconfig.json",
        "{\n  // JSONC with comments and trailing commas\n  \"compilerOptions\": {\n    \"baseUrl\": \".\",\n    \"paths\": {\n      \"@/*\": [\"src/*\"],\n      \"~/lib/*\": [\"src/lib/*\"],\n      \"#config\": [\"src/settings.ts\"],\n    },\n  },\n}\n",
    );
    project.write(
        "web/src/app.ts",
        "import { foo } from '@/utils/foo';\nimport bar from '~/lib/bar';\nimport cfg from '#config';\nconst lazy = await import('./lazy');\nimport '@/missing/thing';\nimport 'react';\n",
    );
    project.write("web/src/utils/foo.ts", "export const foo = 1;");
    project.write("web/src/lib/bar/index.ts", "export default 2;");
    project.write("web/src/settings.ts", "export default {};");
    project.write(
        "web/src/lazy.tsx",
        "export default () => import('@/utils/foo');",
    );
    project.write("web/src/other.js", "const m = require('@/utils/foo.js');");
    project.write("web/src/unrelated.ts", "export const nothing = 0;");

    assert_eq!(
        project.deps(&["web/src/app.ts"]),
        "imports (4)\n  web/src/lazy.tsx\n  web/src/lib/bar/index.ts\n  web/src/settings.ts\n  web/src/utils/foo.ts\nimported by (0)\nunresolved (1)\n  @/missing/thing\n",
    );
    assert_eq!(
        project.deps(&["web/src/utils/foo.ts"]),
        "imports (0)\nimported by (3)\n  web/src/app.ts\n  web/src/lazy.tsx\n  web/src/other.js\n",
    );
    assert_eq!(
        project.deps(&["web/src/settings.ts", "web"]),
        "imports (0)\nimported by (1)\n  web/src/app.ts\n",
    );
    assert_eq!(
        project.deps(&["web/src/lib/bar/index.ts", "web"]),
        "imports (0)\nimported by (1)\n  web/src/app.ts\n",
    );
}
