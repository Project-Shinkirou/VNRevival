import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import {runInNewContext} from 'node:vm'
const code=readFileSync(new URL('./worker.mjs',import.meta.url),'utf8').replace('export function open','function open')
function setup(paths) {
  const nodes=new Map(), data=new Map(), writes=[], deletions=[]
  const FS={
    mkdir(){}, mkdirTree(){}, create(p){const n={};nodes.set(p,n);return n},
    writeFile:(p,b)=>data.set(p,b), readFile:p=>data.get(p),
    readdir:()=>[...data.keys()].map(p=>p.slice(6)),lstat:()=>({mode:1}),isDir:()=>false,isFile:()=>true
  }
  const m={FS}
  const open=runInNewContext(code+'\nopen',{instance:()=>m,openPortableSession:(h,opt)=>opt,Map})
  const host={paths,files:[{size:4}],saves:new Map([['vnr/state',Uint8Array.of(5)]]),
    readAt(id,pos,dst){assert.equal(id,0);dst.fill(pos);return dst.length},
    write:(k,b)=>writes.push([k,b[0]]),remove:k=>deletions.push(k)}
  return {options:open({instance:()=>m,openPortableSession:(h,opt)=>opt},null,host),nodes,data,writes,deletions}
}
for(const path of ['../bad','x/../bad','/bad','C:/bad','x\\y']) assert.throws(()=>setup([path]),/Unsafe/)
const {options,nodes,data,writes,deletions}=setup(['sample.bin'])
const ops=nodes.get('/game/sample.bin').stream_ops, b=new Uint8Array(4)
assert.equal(ops.read(null,b,1,3,2),2)
assert.deepEqual([...b],[0,2,2,0])
assert.throws(()=>ops.write(),/read only/)
options.flush()
assert.equal(writes.length,0)
data.set('/user/state',Uint8Array.of(6))
options.flush()
assert.deepEqual(writes,[['vnr/state',6]])
data.clear()
options.flush()
assert.deepEqual(deletions,['vnr/state'])
console.log('Worker mount, short read, path rejection and changed-save callbacks passed (isolated JS)')
