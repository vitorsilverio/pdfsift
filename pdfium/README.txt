At release time, scripts/bundle-pdfium.sh fills this folder with the PDFium
library for the platform (plus its LICENSE and licenses/), and dist ships it
next to the pdfsift executable. pdfsift looks for the library here.
See THIRD_PARTY_LICENSES and docs/release-0.1.0.md.
