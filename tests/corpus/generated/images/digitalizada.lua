-- Turns the `::: digitalizada` div of source.md (one image, the scanned page) into a
-- page that holds only that image, in each producer's own way. Used by every
-- <producer>.yaml of this document.
--
--   LaTeX:  a page with no header, the image as a full-paper background (eso-pic),
--           then a second copy of that page with an invisible OCR-like text layer
--           (text render mode 3, package pdfrender) typeset from scan-texto.tex with
--           the same layout that produced the scan, so the words sit on the image.
--   Typst:  a page with zero margins, no header/footer, the image filling it.
--   HTML:   left as a div; chrome.css puts it on a named page with zero margins.
--   ODT:    the image paragraph gets the "Digitalizada" style of the reference
--           document (page break before and after) and the text-area height.

local function image_of(div)
  local img
  div:walk({ Image = function(i) img = img or i end })
  return img
end

function Div(div)
  if not div.classes:includes("digitalizada") then return nil end
  local img = image_of(div)
  if not img then return nil end
  local src = img.src

  if FORMAT:match("latex") then
    local bg = "\\AddToShipoutPictureBG*{\\includegraphics[width=\\paperwidth,height=\\paperheight]{"
      .. src .. "}}"
    return pandoc.RawBlock("latex", table.concat({
      "\\clearpage\\thispagestyle{empty}" .. bg .. "\\null\\clearpage",
      "\\thispagestyle{empty}" .. bg,
      "{\\pdfrender{TextRenderingMode=Invisible}\\input{scan-texto.tex}\\par}",
      "\\clearpage",
    }, "\n"))
  elseif FORMAT:match("typst") then
    return pandoc.RawBlock("typst",
      '#page(margin: 0pt, header: none, footer: none, numbering: none)[#image("'
      .. src .. '", width: 100%, height: 100%)]')
  elseif FORMAT:match("odt") or FORMAT:match("opendocument") then
    img.attributes.height = "9in"
    return pandoc.Div({ pandoc.Para({ img }) }, { ["custom-style"] = "Digitalizada" })
  end
  return nil
end
