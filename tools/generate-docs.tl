;; Takolisp Standard Library Documentation Generator
;;
;; Generates a self-contained, zero-JavaScript HTML reference page
;; (`takolisp-docs.html`) by introspecting all loaded built-in modules via
;; `meta` and writing the output via `fs`.
;;
;; Usage:
;;   cargo run -- docs/generate.tl

(import meta)
(import fs)
(import str)

;; --- String & list utilities -------------------------------------------------

(define (escape-html s)
  (str.replace
    (str.replace
      (str.replace
        (str.replace s "&" "&amp;")
        "<" "&lt;")
      ">" "&gt;")
    "\"" "&quot;"))

(define (filter pred xs)
  (if (empty? xs)
      '()
      (if (pred (first xs))
          (cons (first xs) (filter pred (rest xs)))
          (filter pred (rest xs)))))

(define (map-list f xs)
  (if (empty? xs)
      '()
      (cons (f (first xs)) (map-list f (rest xs)))))

(define (symbol-slug name)
  (if (= name "-")
      "minus"
      (str.replace
        (str.replace
          (str.replace
            (str.replace
              (str.replace
                (str.replace
                  (str.replace
                    (str.replace
                      (str.replace
                        (str.replace
                          (str.replace name "!=" "not-eq")
                          "<=" "lte")
                        ">=" "gte")
                      "<" "lt")
                    ">" "gt")
                  "=" "eq")
                "+" "plus")
              "*" "mul")
            "/" "div")
          "?" "-p")
        "!" "-bang")))

;; --- Special forms (not exported as bindings in 'global) ---------------------

(define special-forms
  (list
    (list "and"
          "(and expr ...)"
          "Evaluate expressions left to right, short-circuiting and returning the first #false value, or the last value (#true if no expressions are given).")
    (list "begin"
          "(begin expr ...)"
          "Evaluate expressions in sequence and return the value of the last expression, or nil if empty.")
    (list "define"
          "(define name expr) / (define (name param ...) body ...)"
          "Bind a variable or named function in the current module.")
    (list "if"
          "(if cond then [else])"
          "Evaluate cond; if truthy (anything other than #false), evaluate and return then, otherwise evaluate else (or return nil if omitted).")
    (list "import"
          "(import module [as alias]) / (import \"path.tl\" [as alias])"
          "Top-level only. Load a built-in or file module and bind it to an alias (defaulting to the module name or file stem) for qualified lookups such as alias.name.")
    (list "lambda"
          "(lambda (param ...) body ...)"
          "Create an anonymous closure capturing lexical bindings from enclosing scopes.")
    (list "let"
          "(let ((name expr) ...) body ...)"
          "Bind local variables sequentially (each initializer may reference earlier bindings) and evaluate body expressions in the new scope.")
    (list "or"
          "(or expr ...)"
          "Evaluate expressions left to right, short-circuiting and returning the first truthy value, or #false if all evaluate to #false (or if none are given).")
    (list "quote"
          "(quote datum) / 'datum"
          "Return datum unevaluated as a literal value (symbol, list, or constant).")
    (list "while"
          "(while pred body ...)"
          "Repeatedly evaluate pred; while truthy (anything other than #false), evaluate body expressions in sequence. Always returns nil.")))

;; --- Module discovery & metadata ---------------------------------------------

(define (stdlib-modules)
  (let ((mods (filter (lambda (m) (and (symbol? m) (!= m 'user)))
                      (meta.modules)))
        (globals (filter (lambda (m) (= m 'global)) mods))
        (others (filter (lambda (m) (!= m 'global)) mods)))
    (concat globals others)))

(define (count-bindings mods)
  (if (empty? mods)
      0
      (+ (len (meta.bindings (first mods)))
         (count-bindings (rest mods)))))

(define (module-summary mod)
  (if (= mod 'global)
      "Available everywhere without an import."
      (if (= mod 'fs)
          "UTF-8 file input and output. Load with (import fs)."
          (if (= mod 'meta)
              "Runtime module, binding, and docstring introspection. Load with (import meta)."
              (if (= mod 'str)
                  "UTF-8 string manipulation utilities. Load with (import str)."
                  (if (= mod 'vec)
                      "In-place vector mutation utilities. Load with (import vec)."
                      (str "Built-in module. Load with (import " (str mod) ").")))))))

(define (qualified-label mod name-str)
  (if (= mod 'global)
      (escape-html name-str)
      (str "<span class=\"mod-prefix\">" (escape-html (str mod)) ".</span>" (escape-html name-str))))

(define (qualified-plain mod name-str)
  (if (= mod 'global)
      name-str
      (str (str mod) "." name-str)))

;; --- Rendering helpers -------------------------------------------------------

(define (render-entry id display-html signature desc)
  (let ((esc-id (escape-html id))
        (esc-sig (escape-html signature))
        (esc-desc (escape-html desc)))
    (str "<article class=\"entry\" id=\"" esc-id "\">\n"
         "  <div class=\"entry-head\">\n"
         "    <h3 class=\"entry-name\"><code>" display-html "</code></h3>\n"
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
        (id (str "sf-" (symbol-slug name))))
    (render-entry id (escape-html name) sig desc)))

(define (render-binding-entry mod sym)
  (let ((mod-str (str mod))
        (name-str (str sym))
        (doc (meta.docstring mod sym))
        (id (str "fn-" mod-str "-" (symbol-slug name-str)))
        (display-html (qualified-label mod name-str)))
    (if (empty? doc)
        (render-entry id display-html (str "(" name-str ")") "")
        (let ((lines (str.split doc "\n"))
              (sig (first lines))
              (desc (str.trim (str.join (rest lines) "\n"))))
          (render-entry id display-html sig desc)))))

(define (render-special-forms-section)
  (str "<section class=\"doc-section\" id=\"special-forms\">\n"
       "  <div class=\"section-head\">\n"
       "    <h2><a href=\"#special-forms\">Special Forms</a></h2>\n"
       "    <span class=\"count\">" (len special-forms) " forms</span>\n"
       "  </div>\n"
       "  <p class=\"section-note\">Core syntax handled directly by the compiler rather than bound as functions in <code>global</code>.</p>\n"
       "  <div class=\"entries\">\n"
       (str.join (map-list render-special-form-entry special-forms) "\n")
       "\n  </div>\n"
       "</section>"))

(define (render-module-section mod)
  (let ((mod-str (str mod))
        (sec-id (str "mod-" (escape-html mod-str)))
        (bindings (meta.bindings mod))
        (import-badge (if (= mod 'global)
                          ""
                          (str "    <code class=\"import-pill\">(import " (escape-html mod-str) ")</code>\n"))))
    (str "<section class=\"doc-section\" id=\"" sec-id "\">\n"
         "  <div class=\"section-head\">\n"
         "    <h2><a href=\"#" sec-id "\">Module <code>" (escape-html mod-str) "</code></a></h2>\n"
         "    <span class=\"count\">" (len bindings) " bindings</span>\n"
         "  </div>\n"
         "  <div class=\"section-meta\">\n"
         "    <p class=\"section-note\">" (escape-html (module-summary mod)) "</p>\n"
         import-badge
         "  </div>\n"
         "  <div class=\"entries\">\n"
         (str.join (map-list (lambda (sym) (render-binding-entry mod sym)) bindings) "\n")
         "\n  </div>\n"
         "</section>")))

(define (render-sidebar-special-forms)
  (str "<details class=\"nav-group\" open>\n"
       "  <summary><a href=\"#special-forms\">Special Forms</a> <span class=\"nav-count\">" (len special-forms) "</span></summary>\n"
       "  <ul>\n"
       (str.join
         (map-list
           (lambda (form)
             (let ((name (nth form 0))
                   (id (str "sf-" (symbol-slug name))))
               (str "    <li><a href=\"#" (escape-html id) "\"><code>" (escape-html name) "</code></a></li>")))
           special-forms)
         "\n")
       "\n  </ul>\n"
       "</details>"))

(define (render-sidebar-module mod)
  (let ((mod-str (str mod))
        (sec-id (str "mod-" (escape-html mod-str)))
        (bindings (meta.bindings mod)))
    (str "<details class=\"nav-group\" open>\n"
         "  <summary><a href=\"#" sec-id "\">" (escape-html mod-str) "</a> <span class=\"nav-count\">" (len bindings) "</span></summary>\n"
         "  <ul>\n"
         (str.join
           (map-list
             (lambda (sym)
               (let ((name-str (str sym))
                     (id (str "fn-" mod-str "-" (symbol-slug name-str))))
                 (str "    <li><a href=\"#" (escape-html id) "\"><code>" (escape-html (qualified-plain mod name-str)) "</code></a></li>")))
             bindings)
           "\n")
         "\n  </ul>\n"
         "</details>")))

(define (render-quick-jump mods)
  (str "<nav class=\"quick-jump\" aria-label=\"Sections\">\n"
       "  <a href=\"#special-forms\">Special Forms</a>\n"
       (str.join
         (map-list
           (lambda (mod)
             (let ((mod-str (str mod)))
               (str "  <a href=\"#mod-" (escape-html mod-str) "\">" (escape-html mod-str) "</a>")))
           mods)
         "\n")
       "\n</nav>"))

;; --- Embedded CSS ------------------------------------------------------------

(define page-css "
:root {
  --bg: #ffffff;
  --surface: #f8f9fa;
  --code-bg: #f3f4f6;
  --border: #e5e7eb;
  --border-strong: #d1d5db;
  --text: #18181b;
  --text-secondary: #3f3f46;
  --muted: #71717a;
  --accent: #2563eb;
  --accent-soft: #eff6ff;
  --mono: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, \"Liberation Mono\", monospace;
  --sans: system-ui, -apple-system, BlinkMacSystemFont, \"Segoe UI\", Roboto, sans-serif;
}

* {
  box-sizing: border-box;
}

html {
  scroll-behavior: smooth;
}

body {
  margin: 0;
  background: var(--bg);
  color: var(--text);
  font-family: var(--sans);
  font-size: 15px;
  line-height: 1.6;
  -webkit-font-smoothing: antialiased;
}

a {
  color: var(--accent);
  text-decoration: none;
}

a:hover {
  text-decoration: underline;
}

code, pre {
  font-family: var(--mono);
}

.layout {
  display: grid;
  grid-template-columns: 260px minmax(0, 1fr);
  min-height: 100vh;
}

.sidebar {
  position: sticky;
  top: 0;
  height: 100vh;
  overflow-y: auto;
  background: var(--surface);
  border-right: 1px solid var(--border);
  padding: 1.5rem 1.25rem 2rem;
}

.brand {
  display: block;
  padding-bottom: 1rem;
  margin-bottom: 1rem;
  border-bottom: 1px solid var(--border);
  color: var(--text);
}

.brand:hover {
  text-decoration: none;
}

.brand-title {
  display: block;
  font-size: 1.1rem;
  font-weight: 700;
  letter-spacing: -0.01em;
}

.brand-sub {
  display: block;
  font-size: 0.8rem;
  color: var(--muted);
  margin-top: 0.15rem;
}

.nav-group {
  margin-bottom: 0.9rem;
}

.nav-group summary {
  display: flex;
  align-items: center;
  justify-content: space-between;
  cursor: pointer;
  list-style: none;
  font-size: 0.78rem;
  font-weight: 600;
  text-transform: uppercase;
  letter-spacing: 0.05em;
  color: var(--muted);
  padding: 0.35rem 0.25rem;
  user-select: none;
}

.nav-group summary::-webkit-details-marker {
  display: none;
}

.nav-group summary a {
  color: inherit;
}

.nav-group summary a:hover {
  color: var(--text);
  text-decoration: none;
}

.nav-count {
  font-size: 0.72rem;
  font-weight: 500;
  color: var(--muted);
  background: var(--code-bg);
  border-radius: 999px;
  padding: 0.05rem 0.45rem;
}

.nav-group ul {
  list-style: none;
  margin: 0.25rem 0 0;
  padding: 0;
}

.nav-group li {
  margin: 0;
}

.nav-group li a {
  display: block;
  padding: 0.22rem 0.5rem;
  border-radius: 5px;
  color: var(--text-secondary);
  font-size: 0.85rem;
}

.nav-group li a:hover {
  background: var(--code-bg);
  color: var(--text);
  text-decoration: none;
}

.content {
  max-width: 860px;
  width: 100%;
  padding: 2.5rem 3rem 4rem;
}

.page-header {
  padding-bottom: 1.75rem;
  margin-bottom: 2.25rem;
  border-bottom: 1px solid var(--border);
}

.page-header h1 {
  margin: 0;
  font-size: 2rem;
  line-height: 1.2;
  letter-spacing: -0.02em;
}

.lead {
  margin: 0.65rem 0 1.15rem;
  color: var(--text-secondary);
  font-size: 1rem;
}

.stats {
  display: flex;
  flex-wrap: wrap;
  gap: 0.5rem;
  margin-bottom: 1rem;
}

.stat {
  font-size: 0.8rem;
  color: var(--text-secondary);
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: 999px;
  padding: 0.2rem 0.7rem;
}

.quick-jump {
  display: flex;
  flex-wrap: wrap;
  gap: 0.5rem;
}

.quick-jump a {
  font-size: 0.85rem;
  font-weight: 500;
  color: var(--accent);
  background: var(--accent-soft);
  border-radius: 6px;
  padding: 0.28rem 0.7rem;
}

.quick-jump a:hover {
  text-decoration: none;
  background: #dbeafe;
}

.doc-section {
  margin-bottom: 3.25rem;
  scroll-margin-top: 1.5rem;
}

.section-head {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  gap: 1rem;
  padding-bottom: 0.5rem;
  border-bottom: 2px solid var(--border);
}

.section-head h2 {
  margin: 0;
  font-size: 1.4rem;
  letter-spacing: -0.015em;
}

.section-head h2 a {
  color: var(--text);
}

.section-head h2 a:hover {
  color: var(--accent);
  text-decoration: none;
}

.section-head h2 code {
  font-size: 0.92em;
  background: var(--code-bg);
  padding: 0.08rem 0.4rem;
  border-radius: 5px;
}

.count {
  font-size: 0.82rem;
  color: var(--muted);
  white-space: nowrap;
}

.section-meta {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 0.75rem;
  margin: 0.75rem 0 1.25rem;
}

.section-note {
  margin: 0.75rem 0 1.25rem;
  color: var(--text-secondary);
  font-size: 0.92rem;
}

.section-meta .section-note {
  margin: 0;
}

.section-note code,
.import-pill {
  font-size: 0.86em;
  background: var(--code-bg);
  padding: 0.12rem 0.42rem;
  border-radius: 4px;
}

.import-pill {
  color: var(--text);
  border: 1px solid var(--border);
}

.entries {
  display: flex;
  flex-direction: column;
  gap: 0.9rem;
}

.entry {
  padding: 1rem 1.15rem;
  border: 1px solid var(--border);
  border-radius: 8px;
  background: var(--bg);
  scroll-margin-top: 1.25rem;
  transition: border-color 0.15s ease, background-color 0.15s ease;
}

.entry:target {
  border-color: var(--accent);
  background: var(--accent-soft);
}

.entry-head {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  gap: 0.75rem;
  margin-bottom: 0.5rem;
}

.entry-name {
  margin: 0;
  font-size: 1rem;
  font-weight: 600;
}

.mod-prefix {
  color: var(--muted);
  font-weight: 400;
}

.permalink {
  color: var(--border-strong);
  font-family: var(--mono);
  font-size: 0.9rem;
  padding: 0 0.25rem;
}

.entry:hover .permalink,
.permalink:focus {
  color: var(--accent);
  text-decoration: none;
}

.signature {
  margin: 0 0 0.55rem;
  padding: 0.5rem 0.75rem;
  background: var(--code-bg);
  border-left: 3px solid var(--border-strong);
  border-radius: 4px;
  font-size: 0.88rem;
  overflow-x: auto;
  color: var(--text);
}

.entry:target .signature {
  border-left-color: var(--accent);
  background: #ffffff;
}

.desc {
  margin: 0;
  color: var(--text-secondary);
  font-size: 0.93rem;
}

.page-footer {
  margin-top: 3rem;
  padding-top: 1.25rem;
  border-top: 1px solid var(--border);
  color: var(--muted);
  font-size: 0.84rem;
}

.page-footer code {
  background: var(--code-bg);
  padding: 0.1rem 0.35rem;
  border-radius: 4px;
}

@media (max-width: 820px) {
  .layout {
    grid-template-columns: 1fr;
  }

  .sidebar {
    position: static;
    height: auto;
    border-right: none;
    border-bottom: 1px solid var(--border);
    padding: 1.25rem 1.25rem 1rem;
  }

  .content {
    padding: 1.75rem 1.25rem 3rem;
  }
}
")

;; --- Document assembly -------------------------------------------------------

(define (render-document)
  (let ((mods (stdlib-modules))
        (total-bindings (count-bindings mods))
        (total-forms (len special-forms))
        (sidebar-html (str (render-sidebar-special-forms)
                           "\n"
                           (str.join (map-list render-sidebar-module mods) "\n")))
        (sections-html (str (render-special-forms-section)
                            "\n"
                            (str.join (map-list render-module-section mods) "\n"))))
    (str "<!DOCTYPE html>\n"
         "<html lang=\"en\">\n"
         "<head>\n"
         "  <meta charset=\"utf-8\">\n"
         "  <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n"
         "  <title>Takolisp Standard Library Reference</title>\n"
         "  <style>" page-css "</style>\n"
         "</head>\n"
         "<body>\n"
         "  <div class=\"layout\">\n"
         "    <aside class=\"sidebar\" aria-label=\"Table of contents\">\n"
         "      <a class=\"brand\" href=\"#top\">\n"
         "        <span class=\"brand-title\">Takolisp</span>\n"
         "        <span class=\"brand-sub\">Standard Library Reference</span>\n"
         "      </a>\n"
         "      <nav>\n"
         sidebar-html
         "\n      </nav>\n"
         "    </aside>\n"
         "    <main class=\"content\" id=\"top\">\n"
         "      <header class=\"page-header\">\n"
         "        <h1>Takolisp Standard Library</h1>\n"
         "        <p class=\"lead\">Self-contained reference for Takolisp special forms and built-in modules, generated directly via runtime introspection.</p>\n"
         "        <div class=\"stats\">\n"
         "          <span class=\"stat\">" total-forms " special forms</span>\n"
         "          <span class=\"stat\">" (len mods) " modules</span>\n"
         "          <span class=\"stat\">" total-bindings " built-in bindings</span>\n"
         "        </div>\n"
         (render-quick-jump mods)
         "\n      </header>\n"
         sections-html
         "\n      <footer class=\"page-footer\">\n"
         "        Generated by <code>docs/generate.tl</code> using Takolisp's <code>meta</code> and <code>fs</code> modules.\n"
         "      </footer>\n"
         "    </main>\n"
         "  </div>\n"
         "</body>\n"
         "</html>\n")))

(define output-path "takolisp-docs.html")
(fs.write output-path (render-document))
(println "Wrote" output-path)
