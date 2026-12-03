"""Build the reachable IC DB workload at each entity and operation count in disposable fixtures."""

import argparse
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[3]
CURRENT = "ic-db-entity-growth-canister"
# All eight use an admitted (category, id) range with ascending IDs.
FILTERS = [None, ("amount", "ge"), ("amount", "le"), ("amount", "eq"),
           ("amount", "gt"), ("amount", "lt"), ("id", "ge"), ("id", "le")]


def query(condition):
    chain = 'database.query::<$entity>().filter("category", Comparison::Eq, category)'
    if condition:
        field, op = condition
        value = "id" if field == "id" else "amount"
        chain += f'.filter("{field}", Comparison::{op.title()}, {value})'
    terminal = '.order_by(&["id"]).limit(2).fetch()'
    return chain + terminal + '.unwrap().rows.iter().map(|v| (v.id,v.category,v.amount)).collect()'


def endpoint(count, shapes):
    # Use one typed call site per terminal and entity.
    insert = '''let mut batch = Batch::new();
        batch.insert(&$entity {id, category, amount}).unwrap(); database.commit(batch).unwrap();'''
    lookup = 'database.get::<$entity>(id)'
    setup = '''let memory = host.open_memory(&StableKey::parse(KEY).unwrap()).unwrap();
        let mut database = Database::open(memory, schema_for_open()).unwrap();'''
    run = 'with_host(|host| { BODY })'
    arms = [
        f'0 => {{ {insert} Vec::new() }}',
        f'1 => {lookup}.unwrap().iter().map(|v| (v.id,v.category,v.amount)).collect()',
    ]
    arms.extend(f'{i+2} => {query(cond)}' for i, cond in enumerate(FILTERS[:shapes]))
    operations = 'match mode { ' + ',\n'.join(arms) + ', _ => panic!("mode") }'

    def dispatch(selectors):
        arms = ',\n'.join(f'{i} => operate!(Entry{i:02})' for i in selectors)
        return ('macro_rules! operate { ($entity:ident) => {{' + operations + '}} }\n'
                + 'match selector {' + arms + ', _ => panic!("selector") }')

    if count > 32:
        # A single dispatcher with 1,024 fluent call sites exceeds the IC's
        # per-function complexity limit. Keep the entity and query reachability.
        groups = range(0, count, 16)
        helpers = ''.join(
            f'#[inline(never)] fn group_{i}(database: &mut Database, selector: u8, mode: u8, '
            + '(id, category, amount): Row) -> Vec<Row> {\n'
            + dispatch(range(i, i + 16)) + '\n}\n' for i in groups
        )
        routes = ','.join(f'{i // 16} => group_{i}(&mut database, selector, mode, (id, category, amount))'
                          for i in groups)
        body = setup + helpers + 'match selector / 16 {' + routes + ', _ => panic!("selector") }'
    else:
        body = setup + '\n' + dispatch(range(count))
    return '''
// exercise
// Run one runtime-selected typed operation for the growth comparison.
// guard  : admits fixture frame 2.
// limits : 64 KiB request and reply.
#[ic_platform_runtime::update(runtime = ic_platform_runtime, name = "exercise",
    guard = crate::transport::admit::<2>, decode = crate::transport::decode::<_,2>,
    encode = crate::transport::encode::<_,2>, max_bytes = 65_536,
    on_error = crate::transport::endpoint_error)]
fn exercise((selector,mode,(id,category,amount)): (u8,u8,Row)) -> Vec<Row> {
''' + run.replace("BODY", body) + '\n}\n'


def host_source(original, shapes):
    """Reuse each released fixture's actual startup, grants and schema-open logic."""
    source = (original[:original.index('// exercise\n')]
              + original[original.index('const KEY:'):original.index('fn operate<E')]
              + original[original.index('/// Logical owner'):])
    source = source.replace('type Observation = (Option<Row>, Vec<Row>, Vec<Row>, u64, u8);', '')
    start = source.index('        fn dispatch(')
    source = source[:start] + source[source.index('\n    };', start):]
    if shapes:
        source += 'use ic_db::Comparison;\n'
    return source


def build(root, out):
    files = subprocess.check_output(
        ["git", "ls-files", "-z", "--cached", "--others", "--exclude-standard", "--", "Cargo*", "crates", "LICENSE.md", "README.md",
         "rust-toolchain.toml", "qualification"], cwd=ROOT,
    )
    for name in filter(None, files.decode().split("\0")):
        if not (ROOT / name).exists():
            continue
        dest = root / name
        dest.parent.mkdir(exist_ok=True, parents=True)
        shutil.copyfile(ROOT / name, dest)
    workspace = root / "qualification"
    current = (workspace / CURRENT / "src/lib.rs").read_text()
    for count in (1, 8, 32, 128, 256):
        for shapes in ((8,) if count > 32 else (0, 1, 8)):
            package = CURRENT
            source = host_source(current, shapes)
            selected = ['retained-host']
            if count > 32:
                # Extend the fixture's largest declaration group for this capacity control.
                last = "Entry31 = 31,"
                assert source.count(last) == 1
                extra = "".join(f"        Entry{i:02} = {i},\n" for i in range(32, count))
                source = source.replace(last, last + "\n" + extra)
                selected.append('entities-32')
            elif count > 1:
                selected.append(f'entities-{count}')
            features = ['--features', ','.join(selected)]
            (workspace / package / 'src/lib.rs').write_text(source + endpoint(count, shapes))
            subprocess.run(
                ["cargo", "build", "--locked", "--release", "--target",
                 "wasm32-unknown-unknown", "-p", package, *features],
                cwd=workspace, check=True,
                env=dict(os.environ, CARGO_TARGET_DIR=str(root / "target")),
            )
            artifact = package.replace("-", "_") + ".wasm"
            wasm = root / "target/wasm32-unknown-unknown/release" / artifact
            dest = out / f'ic-db-{count}-{shapes}.wasm'
            shutil.copyfile(wasm, dest)
            print(dest.name, dest.stat().st_size, flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('output', type=Path)
    args = parser.parse_args()
    args.output.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix='icdb-indexed-growth-') as tmp:
        build(Path(tmp), args.output.resolve())
