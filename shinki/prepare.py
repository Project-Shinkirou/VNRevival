from pathlib import Path
import subprocess,shutil,re
for root,rev in [('corekit','0799e98441e2d7ae71405dd9f212df2a72a4225e'),('formats','4d269ed580b5f115ab9cda73145c9e89eda00f16')]:
    assert subprocess.check_output(['git','-C',root,'rev-parse','HEAD'],text=True).strip()==rev
    assert not subprocess.check_output(['git','-C',root,'status','--porcelain'])
Path('linked').mkdir(exist_ok=True)
for p in Path('../crates').glob('vnr-*'):
    shutil.copytree(p,Path('linked/crates')/p.name,dirs_exist_ok=True)
manifest=Path('../Cargo.toml').read_text().replace(', "crates/vnrevival"','')
manifest=re.sub(r'(?m)^([\w-]+) = \{ git = .*VNTools-rs" \}',r'\1 = { path = "../formats/\1" }',manifest)
Path('linked/Cargo.toml').write_text(manifest)
# Keep the original scalar kernel when Emscripten has no pthread support.
p=Path('linked/crates/vnr-core/src/upscale.rs')
s=p.read_text(encoding='utf8')
marker='    // Small bands are not worth a thread each.'
assert marker in s
s=s.replace(marker,'''    #[cfg(target_arch="wasm32")]
    {
        for r in rows {
            sharpen_row(src, &mut dst[r*stride..(r+1)*stride], w, h, r, t);
        }
        return;
    }
'''+marker)
p.write_text(s,encoding='utf8')
