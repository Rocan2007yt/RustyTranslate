# RustyTranslate · Desktop design

The desktop UI shares these six design principles with other ROCAN Studio apps:

1. Visual hierarchy: one active section, clear page headings and a primary Translate action; secondary operations are grouped.
2. Eight-point grid: 8/16/24-point gaps and 32/40/48-point interactive rows and controls.
3. Typography: 28-point page headings, 16-point card titles, readable 14-point body defaults and 12-point metadata; existing font size preferences remain.
4. Complete images: the sidebar uses the original bundled app icon without cropping; OCR previews retain aspect ratio, and the original full-resolution image reaches OCR unchanged.
5. Layered glass: graphite or light surfaces, translucent white/graphite cards and inset editors with borders; native egui approximation rather than platform-specific system blur.
6. Ambient lighting: restrained orange tint behind cards, separate from text contrast and keyboard focus.

At widths of 880 points and above the optional sidebar is the only section navigation; smaller desktop widths use a single compact horizontal navigation, and editors stack if necessary. Below 600 points (or on Android at any width) the compact Liquid Glass layout is used. The Android native IME, translation and OCR engines, local data, models and settings remain unchanged. Translation remains automatic, with an explicit Translate/retry action. Long text scrolls within bounded editors, and small-height desktop windows scroll vertically so actions are not lost. Menu, configuration, local model download, clipboard, OCR and history/export remain accessible.

## Settings and offline models
Ajustes and Modelos offline are full workspace pages in the same shell rather than floating legacy windows. Preferences retain every original desktop section and explicit save/cancel/reset semantics. Leaving without saving discards the draft with a notice. The model catalog retains all verified pairs and the same opt-in installation routine; it shows the current recommendation, searchable pairs, actual install state, progress and errors. The model worker keeps running if another page is opened. Both pages use the same palette and scroll on small screens; mobile and desktop keep their original data/engine implementations.

## Mobile Liquid Glass
Android shares the original icon, light/dark palette, orange selection accent and ambient gradient with desktop. The compact top and bottom navigation remain pinned; selected sections animate subtly using the existing motion preference. Labels are adapted to the phone width (12-point control labels, 14-point card titles, 18-point section headings) and the existing adjustable font size still applies to content. 8/16-point spacing, translucent bordered cards and inset text editors are used throughout Translate, OCR, History, Settings and Models. The translation screen splits the remaining viewport into two bounded text surfaces or uses side-by-side surfaces in short landscape; OCR keeps the original-aspect-ratio preview bounded so the result area and controls remain available. History, settings and model content scroll only inside the bounded content card, not the page/navigation. No engine, storage format, model catalog, Android clipboard/image picker or native EditText IME bridge changes.
