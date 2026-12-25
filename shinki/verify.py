"""Verify the actual Windows DLL, never pass game data or start a session."""
import ctypes as c
import hashlib,json,sys,tempfile
from pathlib import Path
P,U,S=c.c_void_p,c.c_uint32,c.c_size_t
class Header(c.Structure): _fields_=[('size',U),('version',U)]
class Bytes(c.Structure):
    _fields_=[('data',c.c_char_p),('length',S)]
    def string(self): return c.string_at(c.cast(c.byref(self),c.POINTER(P))[0],self.length).decode()
class Api(c.Structure):
    _fields_=[('header',Header),('layout',c.c_uint64)]+[(k,P) for k in 'describe open input state cancel close extension'.split()]
class DescriptorPrefix(c.Structure):
    _fields_=[('header',Header),('family',Bytes),('plugin',Bytes),('version',Bytes),('behavior',P),('formats',c.POINTER(Bytes)),('count',S)]
def verify(path):
    dll=c.CDLL(str(path.resolve()))
    query=dll.shinki_emu_query
    query.argtypes=[U,c.POINTER(c.POINTER(Api))]
    p=c.POINTER(Api)()
    assert query(3,c.byref(p))==1 and not p
    assert query(4,c.byref(p))==0 and p
    a=p.contents
    assert a.header.size>=c.sizeof(Api) and a.header.version==4 and a.layout==0x53484b4900040002
    assert all(getattr(a,k) for k in 'describe open input state cancel close extension'.split())
    d=(c.c_uint64*128)()
    assert c.CFUNCTYPE(U,P,P)(a.describe)(d,None)==0
    desc=DescriptorPrefix.from_buffer(d)
    assert desc.count==5 and desc.header.version==4
    ext=c.CFUNCTYPE(U,Bytes,U,c.POINTER(P))(a.extension)
    class Entry(c.Structure):
        _fields_=[('plugin',Bytes),('family',Bytes),('api',c.POINTER(Api))]
    class Directory(c.Structure):
        _fields_=[('header',Header),('package',Bytes),('entries',c.POINTER(Entry)),('count',S),('select_game',P)]
    key=b'shinki.emu.multi_core'
    out=P()
    assert ext(Bytes(key,len(key)),1,c.byref(out))==0 and out.value
    directory=Directory.from_address(out.value)
    assert directory.package.string()==desc.plugin.string()=='VNRevival'
    expected=json.loads((Path(__file__).resolve().parents[1] / '.shinki/runtime.json').read_bytes())['implementations']
    assert directory.count==len(expected)==5 and directory.select_game
    for i,row in enumerate(expected):
        entry=directory.entries[i]
        assert entry.plugin.string()==row['plugin_id'] and entry.family.string()==row['family_id']
        buffer=(c.c_uint64*128)()
        assert c.CFUNCTYPE(U,P,P)(entry.api.contents.describe)(buffer,None)==0
        logical=DescriptorPrefix.from_buffer(buffer)
        assert logical.plugin.string()==row['plugin_id'] and logical.family.string()==row['family_id']
        assert logical.count==1 and logical.formats[0].string()==row['family_id']+'.script'
    for suffix in ['probe','cpu_frame','audio_output','session_pause']:
        key=('shinki.emu.'+suffix).encode()
        out=P()
        assert ext(Bytes(key,len(key)),1,c.byref(out))==0 and out.value
        if suffix=='probe':
            class Probe(c.Structure):_fields_=[('header',Header),('probe',P)]
            probe=Probe.from_address(out.value)
            assert probe.header.version==1 and probe.header.size>=c.sizeof(Probe)
            with tempfile.TemporaryDirectory() as tmp:
                name=tmp.encode()
                result=(c.c_uint64*16)()
                assert c.CFUNCTYPE(U,Bytes,P,P)(probe.probe)(Bytes(name,len(name)),result,None)==8
        assert ext(Bytes(key,len(key)),2,c.byref(out))==11 and not out.value
    result=dict(plugin=desc.plugin.string(),family=desc.family.string(),format=desc.formats[0].string(),version=desc.version.string(),layout=hex(a.layout),sha256=hashlib.sha256(path.read_bytes()).hexdigest())
    print(json.dumps(result))
    path.with_suffix('.verified.json').write_text(json.dumps(result,indent=2))
if __name__=='__main__':verify(Path(sys.argv[1]))
