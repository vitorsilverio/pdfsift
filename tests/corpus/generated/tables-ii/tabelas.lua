-- Per-producer table styling for tables-ii, driven by div classes in source.md.
-- Used by every <producer>.yaml of this document (pandoc `filters:`).
--
--   ::: fios          full grid of rules (Typst, LibreOffice, Chrome); LaTeX keeps booktabs
--   ::: sem-fios      no rules at all
--   ::: abaixo        caption below the table, numbered "Tabela N:" in every producer
--   ::: duas-colunas  the rest of the document in two columns
--   ::: larga         (inside duas-colunas) a table spanning both columns
--
-- Chrome needs nothing here: chrome.css styles the same classes (pandoc keeps the divs).
-- LibreOffice: the filter writes XML comments (<!--fios-->, <!--abaixo-->) and
-- <text:section> elements as raw OpenDocument; libreoffice-odt.py turns the markers into
-- styles after pandoc has written the .odt (pandoc's ODT writer hard-codes borderless
-- automatic cell styles, which a reference .odt cannot override).

local function has(div, class)
  for _, c in ipairs(div.classes) do
    if c == class then return true end
  end
  return false
end

local function raw(fmt, s) return pandoc.RawBlock(fmt, s) end

local append -- defined in the dispatch section

local function first_table(blocks)
  for i, b in ipairs(blocks) do
    if b.t == 'Table' then return i, b end
  end
end

local function to_latex(blocks)
  local s = pandoc.write(pandoc.Pandoc(blocks), 'latex')
  return (s:gsub('%s+$', ''))
end

-- Caption inlines of a table, as LaTeX, and the table without its caption.
local function take_caption(tbl)
  local cap = tbl.caption.long
  tbl.caption = pandoc.Caption()
  if #cap == 0 then return nil end
  return to_latex(cap)
end

---------------------------------------------------------------------------- LaTeX
-- longtable does not work in twocolumn mode, so tables in `duas-colunas` become
-- table / table* floats with a tabular built here (multirow/multicolumn, booktabs).
local ALIGN = { AlignLeft = 'l', AlignRight = 'r', AlignCenter = 'c', AlignDefault = 'l' }

local function latex_tabular(tbl, rules)
  local ncols = #tbl.colspecs
  local spec = {}
  for i, cs in ipairs(tbl.colspecs) do spec[i] = ALIGN[tostring(cs[1])] or 'l' end
  local out = { '\\begin{tabular}{@{}' .. table.concat(spec) .. '@{}}' }
  if rules then out[#out + 1] = '\\toprule' end
  local pending = {} -- column -> rows still covered by a rowspan above

  local function emit_row(row, head_cmid)
    local cells, c, cmid = {}, 1, {}
    local function skip_covered()
      while pending[c] and pending[c] > 0 do
        pending[c] = pending[c] - 1
        cells[#cells + 1] = ''
        c = c + 1
      end
    end
    for _, cell in ipairs(row.cells) do
      skip_covered()
      local text = to_latex(cell.contents)
      local rs, cs = cell.row_span, cell.col_span
      if rs > 1 then
        text = '\\multirow{' .. rs .. '}{*}{' .. text .. '}'
        for k = c, c + cs - 1 do pending[k] = rs - 1 end
      end
      if cs > 1 then
        local a = ALIGN[tostring(cell.alignment)]
        if not a or tostring(cell.alignment) == 'AlignDefault' then a = 'c' end
        text = '\\multicolumn{' .. cs .. '}{' .. a .. '}{' .. text .. '}'
        cmid[#cmid + 1] = string.format('\\cmidrule(lr){%d-%d}', c, c + cs - 1)
      end
      cells[#cells + 1] = text
      c = c + cs
    end
    while c <= ncols do skip_covered(); if c <= ncols then cells[#cells + 1] = ''; c = c + 1 end end
    out[#out + 1] = table.concat(cells, ' & ') .. ' \\\\'
    if head_cmid and rules and #cmid > 0 then out[#out + 1] = table.concat(cmid, ' ') end
  end

  local hrows = tbl.head.rows
  for i, row in ipairs(hrows) do emit_row(row, i < #hrows) end
  if rules then out[#out + 1] = '\\midrule' end
  for _, body in ipairs(tbl.bodies) do
    for _, row in ipairs(body.body) do emit_row(row, false) end
  end
  if rules then out[#out + 1] = '\\bottomrule' end
  out[#out + 1] = '\\end{tabular}'
  return table.concat(out, '\n')
end

local function latex_float(div, tbl)
  local wide, rules, below = has(div, 'larga'), not has(div, 'sem-fios'), has(div, 'abaixo')
  local env = wide and 'table*' or 'table'
  local cap = take_caption(tbl)
  local parts = { '\\begin{' .. env .. '}[' .. (wide and 't' or '!htb') .. ']', '\\centering' }
  if wide then parts[#parts + 1] = '\\small\\setlength{\\tabcolsep}{4pt}' end
  if cap and not below then parts[#parts + 1] = '\\caption{' .. cap .. '}' end
  parts[#parts + 1] = latex_tabular(tbl, rules)
  if cap and below then parts[#parts + 1] = '\\caption{' .. cap .. '}' end
  parts[#parts + 1] = '\\end{' .. env .. '}'
  return raw('latex', table.concat(parts, '\n'))
end

local in_columns = false

local function latex_div(div)
  if has(div, 'duas-colunas') then
    in_columns = true
    local blocks = { raw('latex', '\\twocolumn') }
    for _, b in ipairs(div.content) do
      if b.t == 'Table' then
        blocks[#blocks + 1] = latex_float(pandoc.Div({ b }), b)
      elseif b.t == 'Div' then
        append(blocks, latex_div(b) or b)
      else
        blocks[#blocks + 1] = b
      end
    end
    in_columns = false
    return blocks
  end
  local i, tbl = first_table(div.content)
  if not i then return nil end
  if in_columns then
    div.content[i] = latex_float(div, tbl)
    return div.content
  end
  -- One column: pandoc's longtable, with booktabs rules (fios) or none (sem-fios).
  local blocks = {}
  if has(div, 'sem-fios') then
    blocks[#blocks + 1] = raw('latex',
      '\\begingroup\n\\renewcommand{\\toprule}{}\n\\renewcommand{\\midrule}{}\n\\renewcommand{\\bottomrule}{}')
  end
  local cap
  if has(div, 'abaixo') then cap = take_caption(tbl) end
  for _, b in ipairs(div.content) do blocks[#blocks + 1] = b end
  if cap then blocks[#blocks + 1] = raw('latex', '\\captionof{table}{' .. cap .. '}') end
  if has(div, 'sem-fios') then blocks[#blocks + 1] = raw('latex', '\\endgroup') end
  return blocks
end

---------------------------------------------------------------------------- Typst
-- A div becomes `#block[...]`, so set rules inside it stay local to the table.
local function typst_div(div)
  if has(div, 'duas-colunas') then
    -- `set page` is not allowed inside a block: unwrap the div (it runs to the end).
    local blocks = { raw('typst', '#set page(columns: 2)') }
    for _, b in ipairs(div.content) do
      if b.t == 'Div' then append(blocks, typst_div(b)) else blocks[#blocks + 1] = b end
    end
    return blocks
  end
  local sets = {}
  if has(div, 'fios') then sets[#sets + 1] = '#set table(stroke: 0.5pt)' end
  if has(div, 'sem-fios') then sets[#sets + 1] = '#set table.hline(stroke: none)' end
  if has(div, 'abaixo') then
    sets[#sets + 1] = '#show figure.where(kind: table): set figure.caption(position: bottom)'
  end
  local blocks = {}
  if has(div, 'larga') then
    blocks[#blocks + 1] = raw('typst', '#place(top + center, scope: "parent", float: true, clearance: 1.5em)[')
  end
  if #sets > 0 then blocks[#blocks + 1] = raw('typst', table.concat(sets, '\n')) end
  for _, b in ipairs(div.content) do blocks[#blocks + 1] = b end
  if has(div, 'larga') then
    blocks[#blocks + 1] = raw('typst', ']')
    return blocks
  end
  div.content = blocks
  return div
end

---------------------------------------------------------------------------- OpenDocument
local section = 0
local function open_section()
  section = section + 1
  return raw('opendocument', string.format(
    '<text:section text:style-name="SecaoDuasColunas" text:name="Colunas%d">', section))
end
local function close_section() return raw('opendocument', '</text:section>') end

local function odt_div(div)
  if has(div, 'duas-colunas') then
    local blocks = { open_section() }
    for _, b in ipairs(div.content) do
      if b.t == 'Div' and has(b, 'larga') then
        -- A table spanning both columns sits between two 2-column sections.
        blocks[#blocks + 1] = close_section()
        append(blocks, odt_div(b))
        blocks[#blocks + 1] = open_section()
      elseif b.t == 'Div' then
        append(blocks, odt_div(b))
      else
        blocks[#blocks + 1] = b
      end
    end
    blocks[#blocks + 1] = close_section()
    return blocks
  end
  local blocks = {}
  if has(div, 'fios') then blocks[#blocks + 1] = raw('opendocument', '<!--fios-->') end
  if has(div, 'abaixo') then blocks[#blocks + 1] = raw('opendocument', '<!--abaixo-->') end
  for _, b in ipairs(div.content) do blocks[#blocks + 1] = b end
  return blocks
end

---------------------------------------------------------------------------- dispatch
-- A document-level walk: pandoc's Div filters run bottom-up, but a table inside
-- `duas-colunas` must know it is there.
append = function(out, r)
  if r == nil then return end
  if r.t == nil then
    for _, x in ipairs(r) do out[#out + 1] = x end
  else
    out[#out + 1] = r
  end
end

local function walk(blocks, handler)
  local out = {}
  for _, b in ipairs(blocks) do
    local r = nil
    if b.t == 'Div' then r = handler(b) end
    if r == nil then r = b end
    append(out, r)
  end
  return out
end

local handler
if FORMAT:match('latex') then
  handler = latex_div
elseif FORMAT:match('typst') then
  handler = typst_div
elseif FORMAT:match('odt') or FORMAT:match('opendocument') then
  handler = odt_div
end
if not handler then return {} end
return { { Pandoc = function(doc)
  doc.blocks = walk(doc.blocks, handler)
  return doc
end } }
