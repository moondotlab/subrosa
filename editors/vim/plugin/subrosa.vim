" Vim client of the Subrosa editor preview, `sr lsp`. Load this plugin once to enable Rust file activation.
if exists('g:loaded_subrosa_rust')
  finish
endif
let g:loaded_subrosa_rust = 1
let s:docs = {}
let s:elsewhere = {}
let s:job = v:null

function! s:warn(message) abort
  echohl WarningMsg
  echomsg 'SR8301: ' . a:message
  echohl None
endfunction

function! s:server() abort
  if s:job isnot v:null && job_status(s:job) ==# 'run'
    return 1
  endif
  let s:docs = {}
  let s:elsewhere = {}
  let exe = exepath('sr')
  if empty(exe)
    call s:warn('Put sr on the Vim PATH and reopen the Rust file.')
    return 0
  endif
  let s:job = job_start([exe, 'lsp'], #{in_mode: 'lsp', out_mode: 'lsp', err_mode: 'nl', timeout: 5000,
        \ out_cb: function('s:pushed')})
  if job_status(s:job) !=# 'run'
    call s:warn('Cannot start sr lsp.')
    return 0
  endif
  let s:channel = job_getchannel(s:job)
  let caps = #{general: #{positionEncodings: ['utf-8']}, textDocument: #{diagnostic: {}}}
  let init = #{processId: getpid(), rootUri: v:null, capabilities: caps}
  let reply = ch_evalexpr(s:channel, #{method: 'initialize', params: init}, #{timeout: 5000})
  if get(get(get(reply, 'result', {}), 'capabilities', {}), 'positionEncoding', '') !=# 'utf-8'
    call job_stop(s:job)
    call s:warn('This sr has no editor. Run `sr self update` to get version 0.4.0 or later.')
    return 0
  endif
  call ch_sendexpr(s:channel, #{method: 'initialized', params: {}})
  return 1
endfunction

function! s:entries(where, diagnostics, bomb) abort
  let entries = []
  for d in a:diagnostics
    let start = d.range.start
    let col = start.character + 1 - (start.line == 0 && a:bomb ? 3 : 0)
    call add(entries, extend(#{lnum: start.line+1, col: max([1, col]),
          \ type: d.severity == 1 ? 'E' : 'W', text: get(d, 'code', d.source) . ' ' . d.message}, a:where))
  endfor
  return entries
endfunction

" One list shows the results of the buffer, then the compiler results of files that are not open.
function! s:show(buf) abort
  let doc = get(s:docs, a:buf, {})
  let items = get(doc, 'syntax', []) + get(doc, 'rustc', [])
  for uri in sort(keys(s:elsewhere))
    call extend(items, s:elsewhere[uri])
  endfor
  call setbufvar(a:buf, 'subrosa_diagnostics', items)
  for win in win_findbuf(a:buf)
    if get(getloclist(win, #{context: 1}), 'context', '') is# 'subrosa:' . a:buf
      call setloclist(win, [], 'r', #{items: items})
    endif
  endfor
endfunction

" Syntax results come from pulls. Compiler results come from the saved check. Each new list replaces its own kind.
function! s:publish(buf, kind, diagnostics) abort
  let doc = get(s:docs, a:buf, {})
  let doc[a:kind] = s:entries(#{bufnr: a:buf}, a:diagnostics, getbufvar(a:buf, '&bomb'))
  call s:show(a:buf)
endfunction

function! s:pushed(channel, message) abort
  let params = get(a:message, 'params', {})
  if get(a:message, 'method', '') ==# 'window/logMessage'
    echohl WarningMsg
    echomsg params.message
    echohl None
  elseif get(a:message, 'method', '') ==# 'textDocument/publishDiagnostics'
    let bufs = filter(keys(s:docs), {_, buf -> s:docs[buf].uri ==# params.uri})
    let path = substitute(params.uri, '^file://\%(/\ze\a:\)\?', '', '')
    let path = substitute(path, '%\(\x\x\)', '\=eval(''"\x'' . submatch(1) . ''"'')', 'g')
    let s:elsewhere[params.uri] = empty(bufs) ? s:entries(#{filename: path}, params.diagnostics, 0) : []
    if empty(s:elsewhere[params.uri])
      call remove(s:elsewhere, params.uri)
    endif
    for buf in bufs
      if get(params, 'version', s:docs[buf].tick) == s:docs[buf].tick
        call s:publish(str2nr(buf), 'rustc', params.diagnostics)
      endif
    endfor
    " Each buffer with a Subrosa list shows the files that are not open.
    for info in getbufinfo()
      if has_key(info.variables, 'subrosa_diagnostics')
        call s:show(info.bufnr)
      endif
    endfor
  endif
endfunction

function! s:received(buf, tick, channel, reply) abort
  let doc = get(s:docs, a:buf, {})
  if a:channel isnot s:channel || get(doc, 'id', -1) != get(a:reply, 'id', -2)
        \ || getbufvar(a:buf, 'changedtick') != a:tick
    return
  endif
  call remove(doc, 'id')
  if has_key(a:reply, 'error')
    call s:warn(a:reply.error.message)
    return
  endif
  let doc.result = a:reply.result.resultId
  if a:reply.result.kind ==# 'full'
    call s:publish(a:buf, 'syntax', a:reply.result.items)
  endif
endfunction

function! s:close(buf) abort
  if has_key(s:docs, a:buf)
    let doc = remove(s:docs, a:buf)
    call s:publish(a:buf, 'syntax', [])
    if job_status(s:job) ==# 'run'
      call ch_sendexpr(s:channel, #{method: 'textDocument/didClose', params: #{textDocument: #{uri: doc.uri}}})
    endif
  endif
endfunction

function! s:sync() abort
  if &filetype !=# 'rust' || &buftype !=# '' || empty(expand('%:p'))
    return
  endif
  let provider = get(b:, 'subrosa_rust_provider', get(g:, 'subrosa_rust_provider', 'sr'))
  if provider !=# 'sr'
    call s:close(bufnr())
    if get(b:, 'subrosa_conflict', '') !=# provider
      let b:subrosa_conflict = provider
      call s:warn('Rust provider ' . provider . ' is selected. Subrosa will leave it active.')
    endif
    return
  endif
  unlet! b:subrosa_conflict
  if !s:server()
    return
  endif
  let buf = bufnr()
  let doc = get(s:docs, buf, {})
  let tick = b:changedtick
  if has_key(doc, 'id')
    call ch_sendexpr(s:channel, #{method: '$/cancelRequest', params: #{id: doc.id}})
  endif
  if get(doc, 'tick', -1) != tick
    call s:publish(buf, 'syntax', [])
    call s:publish(buf, 'rustc', [])
    let large = line2byte(line('$') + 1) > 524289
    let sep = &fileformat ==# 'dos' ? "\r\n" : (&fileformat ==# 'mac' ? "\r" : "\n")
    let eol = &endofline && !(line('$') == 1 && empty(getline(1)) && line2byte(2) < 0)
    let text = large ? '' : (&bomb ? "\ufeff" : '') . join(getline(1, '$'), sep) . (eol ? sep : '')
    if large || strlen(text) > 524288 || (empty(doc) && len(s:docs) >= 128)
      call s:close(buf)
      call s:warn('The editor supports 128 documents of at most 512 KiB each.')
      return
    endif
    if empty(doc)
      let doc.uri = s:uri()
      let opened = #{uri: doc.uri, languageId: 'rust', version: tick, text: text}
      call ch_sendexpr(s:channel, #{method: 'textDocument/didOpen', params: #{textDocument: opened}})
      let s:docs[buf] = doc
    else
      let changed = #{textDocument: #{uri: doc.uri, version: tick}, contentChanges: [#{text: text}]}
      call ch_sendexpr(s:channel, #{method: 'textDocument/didChange', params: changed})
    endif
    let doc.tick = tick
  endif
  let params = #{textDocument: #{uri: doc.uri}, previousResultId: get(doc, 'result', '')}
  let request = #{method: 'textDocument/diagnostic', params: params}
  let doc.id = ch_sendexpr(s:channel, request, #{callback: function('s:received', [buf, tick])}).id
endfunction

function! s:uri() abort
  let path = has('win32') ? substitute(expand('%:p'), '\\', '/', 'g') : expand('%:p')
  let path = substitute(path, '[% #?]', '\=printf("%%%02X", char2nr(submatch(0)))', 'g')
  return 'file://' . (has('win32') ? '/' : '') . path
endfunction

" The server checks the project for the saved version. A later edit cancels that check.
" A saved project file starts the check of an open Rust document.
function! s:saved() abort
  if s:job isnot v:null && job_status(s:job) ==# 'run' && !empty(s:docs)
    let uri = get(get(s:docs, bufnr(), {}), 'uri', s:uri())
    call ch_sendexpr(s:channel, #{method: 'textDocument/didSave', params: #{textDocument: #{uri: uri}}})
  endif
endfunction

" Applies the first checked edit of a compiler diagnostic on the cursor line. The edit names the buffer version.
function! s:fix() abort
  let doc = get(s:docs, bufnr(), {})
  if !has_key(doc, 'uri') || job_status(s:job) !=# 'run'
    return
  endif
  let line = line('.') - 1
  let range = #{start: #{line: line, character: 0}, end: #{line: line, character: strlen(getline('.')) + (line == 0 && &bomb ? 3 : 0)}}
  let params = #{textDocument: #{uri: doc.uri}, range: range, context: #{diagnostics: []}}
  let reply = ch_evalexpr(s:channel, #{method: 'textDocument/codeAction', params: params}, #{timeout: 5000})
  let actions = type(reply) == v:t_dict ? get(reply, 'result', []) : []
  let change = empty(actions) ? {} : actions[0].edit.documentChanges[0]
  if get(get(change, 'textDocument', {}), 'version', -1) != b:changedtick
    call s:warn('No checked edit is available for this line and buffer version.')
    return
  endif
  " Later edits come first, so each earlier position stays valid.
  for edit in reverse(sort(copy(change.edits), {a, b -> a.range.start.line != b.range.start.line
        \ ? a.range.start.line - b.range.start.line : a.range.start.character - b.range.start.character}))
    let [first, last] = [edit.range.start, edit.range.end]
    let head = strpart(getline(first.line + 1), 0, first.character - (first.line == 0 && &bomb ? 3 : 0))
    let tail = strpart(getline(last.line + 1), last.character - (last.line == 0 && &bomb ? 3 : 0))
    call append(last.line + 1, split(head . edit.newText . tail, "\n", 1))
    call deletebufline('', first.line + 1, last.line + 1)
  endfor
  call s:sync()
endfunction

function! s:diagnostics() abort
  call s:show(bufnr())
  call setloclist(0, [], ' ', #{title: 'Subrosa Rust', context: 'subrosa:' . bufnr(), items: b:subrosa_diagnostics})
  lwindow
endfunction

command! SubrosaDiagnostics call s:diagnostics()
command! SubrosaFix call s:fix()
augroup subrosa_rust
  autocmd!
  autocmd FileType rust call s:sync()
  autocmd TextChanged,TextChangedI,BufWritePost *.rs call s:sync()
  autocmd BufWritePost *.rs,subrosa.toml,subrosa.lock,subrosa.rules,Cargo.toml,Cargo.lock call s:saved()
  autocmd BufUnload,BufFilePre *.rs call s:close(str2nr(expand('<abuf>')))
augroup END
