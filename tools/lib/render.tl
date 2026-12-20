;; HTML page, section, entry, and navigation renderers for the Takolisp doc generator.

(import meta)
(import str)
(import "util.tl")
(import "metadata.tl")

(define (render-entry id display-html signature desc)
  (let ((esc-id (util.escape-html id))
        (esc-sig (util.escape-html signature))
        (esc-desc (util.escape-html desc)))
    (str "<article class=\"entry\" id=\"" esc-id "\">\n"
         "  <div class=\"entry-head\">\n"
         "    <h2 class=\"entry-name\"><code>" display-html "</code></h2>\n"
         "    <a class=\"permalink\" href=\"#" esc-id "\" aria-label=\"Link to entry\">#</a>\n"
         "  </div>\n"
         "  <pre class=\"signature\"><code>" esc-sig "</code></pre>\n"
         (if (empty? desc)
             ""
             (str "  <p class=\"desc\">" esc-desc "</p>\n"))
         "</article>")))

(define (render-special-form-entry form)
  (let ((name (nth form 0))
        (sig (nth form 1))
        (desc (nth form 2))
        (id (str "sf-" (util.symbol-slug name))))
    (render-entry id (util.escape-html name) sig desc)))

(define (render-binding-entry mod sym)
  (let ((mod-str (str mod))
        (name-str (str sym))
        (doc (meta.docstring mod sym))
        (id (str "fn-" mod-str "-" (util.symbol-slug name-str)))
        (display-html (metadata.qualified-label mod name-str)))
    (if (empty? doc)
        (render-entry id display-html (str "(" name-str ")") "")
        (let ((lines (str.split doc "\n"))
              (sig (first lines))
              (desc (str.trim (str.join (rest lines) "\n"))))
          (render-entry id display-html sig desc)))))

(define (render-breadcrumb root-prefix current-label)
  (str "<nav class=\"breadcrumb\" aria-label=\"Breadcrumb\">\n"
       "  <a href=\"" root-prefix "index.html\">Overview</a>\n"
       "  <span aria-hidden=\"true\">/</span>\n"
       "  <span>" current-label "</span>\n"
       "</nav>\n"))

(define (render-special-forms-section)
  (str "<section class=\"doc-section\" id=\"special-forms\">\n"
       "  <div class=\"section-head\">\n"
       "    <h1><a href=\"#special-forms\">Special Forms</a></h1>\n"
       "    <span class=\"count\">" (len metadata.special-forms) " forms</span>\n"
       "  </div>\n"
       "  <p class=\"section-note\">Core syntax handled directly by the compiler rather than bound as functions in <code>global</code>.</p>\n"
       "  <div class=\"entries\">\n"
       (str.join (util.map-list render-special-form-entry metadata.special-forms) "\n")
       "\n  </div>\n"
       "</section>"))

(define (render-module-section mod)
  (let ((mod-str (str mod))
        (esc-mod (util.escape-html mod-str))
        (sec-id (str "mod-" esc-mod))
        (bindings (meta.bindings mod))
        (import-badge (if (= mod 'global)
                          ""
                          (str "    <code class=\"import-pill\">(import " esc-mod ")</code>\n"))))
    (str "<section class=\"doc-section\" id=\"" sec-id "\">\n"
         "  <div class=\"section-head\">\n"
         "    <h1><a href=\"#" sec-id "\">Module <code>" esc-mod "</code></a></h1>\n"
         "    <span class=\"count\">" (len bindings) " bindings</span>\n"
         "  </div>\n"
         "  <div class=\"section-meta\">\n"
         "    <p class=\"section-note\">" (util.escape-html (metadata.module-summary mod)) "</p>\n"
         import-badge
         "  </div>\n"
         "  <div class=\"entries\">\n"
         (str.join (util.map-list (lambda (sym) (render-binding-entry mod sym)) bindings) "\n")
         "\n  </div>\n"
         "</section>")))

(define (render-sidebar-special-forms root-prefix active-key)
  (let ((is-active (= active-key "special-forms"))
        (open-attr (if is-active " open" ""))
        (link-class (if is-active " class=\"active\" aria-current=\"page\"" ""))
        (page-href (str root-prefix "special-forms.html"))
        (entry-prefix (if is-active "#" (str page-href "#"))))
    (str "<details class=\"nav-group\"" open-attr ">\n"
         "  <summary><a href=\"" page-href "\"" link-class ">Special Forms</a> <span class=\"nav-count\">" (len metadata.special-forms) "</span></summary>\n"
         "  <ul>\n"
         (str.join
           (util.map-list
             (lambda (form)
               (let ((name (nth form 0))
                     (id (str "sf-" (util.symbol-slug name))))
                 (str "    <li><a href=\"" entry-prefix (util.escape-html id) "\"><code>" (util.escape-html name) "</code></a></li>")))
             metadata.special-forms)
           "\n")
         "\n  </ul>\n"
         "</details>")))

(define (render-sidebar-module mod root-prefix active-key)
  (let ((mod-str (str mod))
        (esc-mod (util.escape-html mod-str))
        (sec-id (str "mod-" mod-str))
        (is-active (= active-key sec-id))
        (open-attr (if is-active " open" ""))
        (link-class (if is-active " class=\"active\" aria-current=\"page\"" ""))
        (page-href (str root-prefix "modules/" esc-mod ".html"))
        (entry-prefix (if is-active "#" (str page-href "#")))
        (bindings (meta.bindings mod)))
    (str "<details class=\"nav-group\"" open-attr ">\n"
         "  <summary><a href=\"" page-href "\"" link-class ">" esc-mod "</a> <span class=\"nav-count\">" (len bindings) "</span></summary>\n"
         "  <ul>\n"
         (str.join
           (util.map-list
             (lambda (sym)
               (let ((name-str (str sym))
                     (id (str "fn-" mod-str "-" (util.symbol-slug name-str))))
                 (str "    <li><a href=\"" entry-prefix (util.escape-html id) "\"><code>" (util.escape-html (metadata.qualified-plain mod name-str)) "</code></a></li>")))
             bindings)
           "\n")
         "\n  </ul>\n"
         "</details>")))

(define (render-module-card mod)
  (let ((esc-mod (util.escape-html (str mod)))
        (bindings (meta.bindings mod))
        (import-meta (if (= mod 'global)
                         ""
                         (str "  <div class=\"overview-card-meta\"><code class=\"import-pill\">(import " esc-mod ")</code></div>\n"))))
    (str "<a class=\"overview-card\" href=\"modules/" esc-mod ".html\">\n"
         "  <div class=\"overview-card-head\">\n"
         "    <span class=\"overview-card-title\"><code>" esc-mod "</code></span>\n"
         "    <span class=\"count\">" (len bindings) " bindings</span>\n"
         "  </div>\n"
         "  <p class=\"overview-card-desc\">" (util.escape-html (metadata.module-summary mod)) "</p>\n"
         import-meta
         "</a>")))

(define (render-page title root-prefix active-key mods body-html)
  (let ((overview-class (if (= active-key "index")
                            " class=\"nav-overview active\" aria-current=\"page\""
                            " class=\"nav-overview\""))
        (sidebar-html (str "        <a href=\"" root-prefix "index.html\"" overview-class ">Overview</a>\n"
                           (render-sidebar-special-forms root-prefix active-key)
                           "\n"
                           (str.join
                             (util.map-list
                               (lambda (mod) (render-sidebar-module mod root-prefix active-key))
                               mods)
                             "\n"))))
    (str "<!DOCTYPE html>\n"
         "<html lang=\"en\">\n"
         "<head>\n"
         "  <meta charset=\"utf-8\">\n"
         "  <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n"
         "  <title>" (util.escape-html title) "</title>\n"
         "  <link rel=\"icon\" type=\"image/svg+xml\" href=\"" root-prefix "logo.svg\">\n"
         "  <link rel=\"preconnect\" href=\"https://fonts.googleapis.com\">\n"
         "  <link rel=\"preconnect\" href=\"https://fonts.gstatic.com\" crossorigin>\n"
         "  <link rel=\"stylesheet\" href=\"https://fonts.googleapis.com/css2?family=Fira+Code:wght@400..700&amp;family=Fira+Sans:ital,wght@0,400;0,500;0,600;0,700;1,400&amp;display=swap\">\n"
         "  <link rel=\"stylesheet\" href=\"" root-prefix "styles.css\">\n"
         "</head>\n"
         "<body>\n"
         "  <div class=\"layout\">\n"
         "    <aside class=\"sidebar\" aria-label=\"Table of contents\">\n"
         "      <a class=\"brand\" href=\"" root-prefix "index.html\">\n"
         "        <img class=\"brand-logo\" src=\"" root-prefix "logo.svg\" alt=\"\" width=\"42\" height=\"42\">\n"
         "        <span class=\"brand-text\">\n"
         "          <span class=\"brand-title\">Takolisp</span>\n"
         "          <span class=\"brand-sub\">Standard Library Reference</span>\n"
         "        </span>\n"
         "      </a>\n"
         "      <nav>\n"
         sidebar-html
         "\n      </nav>\n"
         "    </aside>\n"
         "    <main class=\"content\" id=\"top\">\n"
         body-html
         "\n      <footer class=\"page-footer\">\n"
         "        Generated by <code>tools/generate-docs.tl</code> using Takolisp's <code>meta</code> and <code>fs</code> modules.\n"
         "      </footer>\n"
         "    </main>\n"
         "  </div>\n"
         "</body>\n"
         "</html>\n")))

(define (render-index-page mods)
  (let ((total-bindings (metadata.count-bindings mods))
        (total-forms (len metadata.special-forms))
        (body-html
          (str "      <header class=\"page-header\">\n"
               "        <img class=\"hero-logo\" src=\"logo.svg\" alt=\"Takolisp logo\" width=\"96\" height=\"96\">\n"
               "        <div class=\"hero-text\">\n"
               "          <h1>Takolisp Standard Library</h1>\n"
               "          <p class=\"lead\">Reference for Takolisp special forms and built-in modules, generated directly via runtime introspection.</p>\n"
               "          <div class=\"stats\">\n"
               "            <span class=\"stat\">" total-forms " special forms</span>\n"
               "            <span class=\"stat\">" (len mods) " modules</span>\n"
               "            <span class=\"stat\">" total-bindings " built-in bindings</span>\n"
               "          </div>\n"
               "        </div>\n"
               "      </header>\n"
               "      <section class=\"overview-section\">\n"
               "        <h2 class=\"overview-heading\">Core Language</h2>\n"
               "        <div class=\"overview-grid\">\n"
               "          <a class=\"overview-card\" href=\"special-forms.html\">\n"
               "            <div class=\"overview-card-head\">\n"
               "              <span class=\"overview-card-title\">Special Forms</span>\n"
               "              <span class=\"count\">" total-forms " forms</span>\n"
               "            </div>\n"
               "            <p class=\"overview-card-desc\">Core syntax handled directly by the compiler rather than bound as functions in <code>global</code>.</p>\n"
               "          </a>\n"
               "        </div>\n"
               "      </section>\n"
               "      <section class=\"overview-section\">\n"
               "        <h2 class=\"overview-heading\">Built-in Modules</h2>\n"
               "        <div class=\"overview-grid\">\n"
               (str.join (util.map-list render-module-card mods) "\n")
               "\n        </div>\n"
               "      </section>")))
    (render-page "Takolisp Standard Library Reference" "" "index" mods body-html)))

(define (render-special-forms-page mods)
  (let ((body-html (str (render-breadcrumb "" "Special Forms")
                        (render-special-forms-section))))
    (render-page "Special Forms - Takolisp Standard Library" "" "special-forms" mods body-html)))

(define (render-module-page mod mods)
  (let ((mod-str (str mod))
        (esc-mod (util.escape-html mod-str))
        (body-html (str (render-breadcrumb "../" (str "Module <code>" esc-mod "</code>"))
                        (render-module-section mod))))
    (render-page (str "Module " mod-str " - Takolisp Standard Library")
                 "../"
                 (str "mod-" mod-str)
                 mods
                 body-html)))
