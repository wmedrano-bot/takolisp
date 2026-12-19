;; Pure string, HTML, and list utilities for the Takolisp doc generator.

(import str)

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

(define (for-each f xs)
  (if (not (empty? xs))
      (begin
        (f (first xs))
        (for-each f (rest xs)))))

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
