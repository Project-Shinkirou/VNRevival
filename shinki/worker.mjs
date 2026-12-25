// Loaded after CoreKit bindings.js and portable.js. One instance per open.
export function open(module, query, host) {
  const m = module.instance(), fs = m.FS
  if (m.mounted || !fs || !(host.saves instanceof Map)) throw Error('Fresh Worker and save snapshot required')
  m.mounted = true
  fs.mkdir('/game')
  fs.mkdir('/user')
  function pathFor(root, name) {
    if (!name || /[\\:\0]/.test(name) || name.split('/').some(s => !s || s === '.' || s === '..'))
      throw Error('Unsafe virtual path')
    const full = root + '/' + name
    fs.mkdirTree(full.slice(0, full.lastIndexOf('/')))
    return full
  }
  host.paths.forEach((path, id) => {
    if (path.toLowerCase().startsWith('vnr/')) return
    const full = pathFor('/game', path)
    const size = host.files[id].size
    if (!Number.isSafeInteger(size) || size < 0) throw Error('Bad file size')
    const node = fs.create(full, 0o444)
    node.usedBytes = size
    node.stream_ops = {...node.stream_ops, read(stream, buffer, offset, length, pos) {
      const n = Math.max(0, Math.min(length, size - pos, 1048576))
      if (n && host.readAt(id, pos, buffer.subarray(offset, offset + n)) !== n)
        throw Error('Short file read')
      return n
    }, write() { throw Error('Game is read only') }}
  })
  let snapshot = new Map()
  for (const [name, bytes] of host.saves) {
    if (!name.startsWith('vnr/')) continue
    fs.writeFile(pathFor('/user', name.slice(4)), bytes)
    snapshot.set(name, bytes.slice())
  }
  function flush() {
    const next = new Map()
    function visit(dir) {
      for (const entry of fs.readdir(dir)) {
        if (entry === '.' || entry === '..') continue
        const path = dir + '/' + entry, stat = fs.lstat(path)
        if (fs.isDir(stat.mode)) { visit(path); continue }
        if (!fs.isFile(stat.mode)) throw Error('Invalid save type')
        const name = 'vnr/' + path.slice(6), bytes = fs.readFile(path), old = snapshot.get(name)
        if (!old || old.length !== bytes.length || old.some((v,i) => v !== bytes[i]))
          host.write(name, bytes.slice())
        next.set(name, bytes)
      }
    }
    visit('/user')
    for (const key of snapshot.keys()) if (!next.has(key)) host.remove(key)
    snapshot = next
  }
  return module.openPortableSession(host, {audio:true, userFiles:['vnr/'], flush, periodic:true})
}
