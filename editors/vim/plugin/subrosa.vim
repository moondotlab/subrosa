" Private Vim client. Load this plugin once to enable Rust file activation.
if exists('g:loaded_subrosa_rust')
  finish
endif
let g:loaded_subrosa_rust = 1
let s:docs = {}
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
  let exe = exepath('sr')
  if empty(exe)
    call s:warn('Put sr on the Vim PATH and reopen the Rust file.')
    return 0
  endif
  let s:job = job_start([exe, 'editor', 'lsp'], #{in_mode: 'lsp', out_mode: 'lsp', err_mode: 'nl', timeout: 5000})
  if job_status(s:job) !=# 'run'
    call s:warn('Cannot start sr editor lsp.')
    return 0
  endif
  let s:channel = job_getchannel(s:job)
  let caps = #{general: #{positionEncodings: ['utf-8']}, textDocument: #{diagnostic: {}}}
  let init = #{processId: getpid(), rootUri: v:null, capabilities: caps}
  let reply = ch_evalexpr(s:channel, #{method: 'initialize', params: init}, #{timeout: 5000})
  if get(get(get(reply, 'result', {}), 'capabilities', {}), 'positionEncoding', '') !=# 'utf-8'
    call job_stop(s:job)
    call s:warn('Use the private sr build with native editor support.')
    return 0
  endif
  call ch_sendexpr(s:channel, #{method: 'initialized', params: {}})
  return 1
endfunction

function! s:publish(buf, items) abort
  call setbufvar(a:buf, 'subrosa_diagnostics', a:items)
  for win in win_findbuf(a:buf)
    if get(getloclist(win, #{context: 1}), 'context', '') is# 'subrosa:' . a:buf
      call setloclist(win, [], 'r', #{items: a:items})
    endif
  endfor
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
    let items = []
    for d in a:reply.result.items
      let start = d.range.start
      let col = start.character + 1 - (start.line == 0 && getbufvar(a:buf, '&bomb') ? 3 : 0)
      call add(items, #{bufnr: a:buf, lnum: start.line+1, col: max([1, col]),
            \ type: d.severity == 1 ? 'E' : 'W', text: d.code . ' ' . d.message})
    endfor
    call s:publish(a:buf, items)
  endif
endfunction

function! s:close(buf) abort
  if has_key(s:docs, a:buf)
    let doc = remove(s:docs, a:buf)
    call s:publish(a:buf, [])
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
    call s:publish(buf, [])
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
      let path = has('win32') ? substitute(expand('%:p'), '\\', '/', 'g') : expand('%:p')
      let path = substitute(path, '[% #?]', '\=printf("%%%02X", char2nr(submatch(0)))', 'g')
      let doc.uri = 'file://' . (has('win32') ? '/' : '') . path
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

function! s:diagnostics() abort
  call setloclist(0, [], ' ', #{title: 'Subrosa Rust', context: 'subrosa:' . bufnr(), items: get(b:, 'subrosa_diagnostics', [])})
  lwindow
endfunction

command! SubrosaDiagnostics call s:diagnostics()
augroup subrosa_rust
  autocmd!
  autocmd FileType rust call s:sync()
  autocmd TextChanged,TextChangedI,BufWritePost *.rs call s:sync()
  autocmd BufUnload,BufFilePre *.rs call s:close(str2nr(expand('<abuf>')))
augroup END
