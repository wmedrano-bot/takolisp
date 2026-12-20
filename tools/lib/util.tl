;; Pure string, HTML, and vec utilities for the Takolisp doc generator.

(import str)
(import vec)

(define (escape-html s)
  (set! s (str.replace s "&" "&amp;"))
  (set! s (str.replace s "<" "&lt;"))
  (set! s (str.replace s ">" "&gt;"))
  (set! s (str.replace s "\"" "&quot;"))
  s)

(define (for-each f xs)
  (while (not (empty? xs))
    (f (first xs))
    (set! xs (rest xs))))

(define (filter pred xs)
  (let ((out (vec)))
    (for-each
      (lambda (x)
        (when (pred x)
          (vec.push! out x)))
      xs)
    out))

(define (map f xs)
  (let ((out (vec)))
    (for-each
      (lambda (x)
        (vec.push! out (f x)))
      xs)
    out))

(define (symbol-slug name)
  (if (= name "-")
      "minus"
      (begin
        (set! name (str.replace name "!=" "not-eq"))
        (set! name (str.replace name "<=" "lte"))
        (set! name (str.replace name ">=" "gte"))
        (set! name (str.replace name "<" "lt"))
        (set! name (str.replace name ">" "gt"))
        (set! name (str.replace name "=" "eq"))
        (set! name (str.replace name "+" "plus"))
        (set! name (str.replace name "*" "mul"))
        (set! name (str.replace name "/" "div"))
        (set! name (str.replace name "?" "-p"))
        (set! name (str.replace name "!" "-bang"))
        name)))
