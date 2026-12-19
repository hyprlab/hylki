(function(){
  /* Find in the message being written (#825). The matches are drawn
     through the CSS Custom Highlight API, so nothing in the document, its
     undo history or the sent message changes. A source message's
     <textarea> is out of the highlights' reach: there the current match is
     the field's selection. Closed from the bar, the match it stopped at is
     left selected, so the caret goes on from there. Case is ignored, as in
     the reader. */
  var hl = !!(window.Highlight && window.CSS && CSS.highlights);
  var all = hl ? new Highlight() : null, cur = hl ? new Highlight() : null;
  if(hl){
    CSS.highlights.set('hylki-find', all);
    CSS.highlights.set('hylki-find-current', cur);
  }
  /* Each match is {a, b} offsets into the text searched, and in the rich
     document its Range `r`. `at` is the current one, -1 for none. */
  var query = '', matches = [], at = -1;
  var BREAK = /^(P|DIV|LI|UL|OL|H[1-6]|BLOCKQUOTE|PRE|TABLE|TR|TD|TH|HR|DL|DT|DD|BR|IMG)$/;

  function field(){ return document.getElementById('src'); }

  /* Lower case of the same length, so offsets still match the text's own:
     a letter whose lower case is longer stays as it is. */
  function fold(s){
    var l = s.toLowerCase();
    if(l.length === s.length) return l;
    var o = '';
    for(var i = 0; i < s.length; i++){
      var c = s[i].toLowerCase();
      o += c.length === 1 ? c : s[i];
    }
    return o;
  }

  /* The body's text as shown, with where each text node starts in it.
     A block or line break between two nodes reads as '\n', which a query
     from a one-line entry never holds, so no match runs across. What the
     editor adds (the folded quote's button) and what is hidden (a folded
     quote) are left out. */
  function collect(){
    var text = '', segs = [];
    function walk(node){
      for(var c = node.firstChild; c; c = c.nextSibling){
        if(c.nodeType === 3){
          if(c.nodeValue.length && c.parentElement.getClientRects().length){
            segs.push([c, text.length]);
            text += c.nodeValue;
          }
        } else if(c.nodeType === 1){
          if(/^(SCRIPT|STYLE)$/.test(c.tagName) || c.hasAttribute('data-hylki-ui')) continue;
          var brk = BREAK.test(c.tagName);
          if(brk) text += '\n';
          walk(c);
          if(brk) text += '\n';
        }
      }
    }
    if(document.body) walk(document.body);
    return {text: text, segs: segs};
  }

  function offsets(text){
    var out = [];
    if(!query) return out;
    var hay = fold(text), i = 0, k;
    while((k = hay.indexOf(query, i)) >= 0){
      out.push({a: k, b: k + query.length});
      i = k + query.length;
    }
    return out;
  }

  /* Every match, the rich document's with its range. The text nodes and
     the matches are both in order, so one pass over each places them. */
  function search(){
    var t = field();
    if(t){ matches = offsets(t.value); return; }
    var c = collect(), list = offsets(c.text), s = 0;
    function point(pos, end){
      while(s < c.segs.length){
        var seg = c.segs[s], stop = seg[1] + seg[0].nodeValue.length;
        if(end ? pos <= stop : pos < stop) return [seg[0], pos - seg[1]];
        s++;
      }
      return null;
    }
    matches = [];
    for(var i = 0; i < list.length; i++){
      var m = list[i], from = point(m.a, false), to = point(m.b, true);
      if(!from || !to) break;
      var r = document.createRange();
      r.setStart(from[0], from[1]);
      r.setEnd(to[0], to[1]);
      m.r = r;
      matches.push(m);
    }
  }

  /* Whether match `m` starts after `r` (a range) or `p` (an offset), or
     at it when `at` is set. */
  function after(m, r, p, same){
    var d = r ? m.r.compareBoundaryPoints(Range.START_TO_START, r) : m.a - p;
    return same ? d >= 0 : d > 0;
  }

  /* The first match from where the caret is, or from the last match
     shown when stepping (`dir`), round the ends. */
  function pick(dir, last){
    var n = matches.length;
    if(!n) return -1;
    var t = field(), r = null, p = 0;
    if(last){ r = last.r || null; p = last.a; }
    else if(t){ p = t.selectionStart; }
    else {
      var sel = getSelection();
      if(sel.rangeCount && document.body.contains(sel.anchorNode)) r = sel.getRangeAt(0);
      else p = -1;
      if(!r){ return 0; }
    }
    if(dir < 0){
      for(var i = n - 1; i >= 0; i--) if(!after(matches[i], r, p, true)) return i;
      return n - 1;
    }
    for(var j = 0; j < n; j++) if(after(matches[j], r, p, !last)) return j;
    return 0;
  }

  function show(){
    var m = matches[at], t = field();
    if(hl){
      all.clear(); cur.clear();
      if(!t) for(var i = 0; i < matches.length; i++) if(i !== at) all.add(matches[i].r);
    }
    if(!m) return;
    if(t){
      /* The field keeps the page's focus, which is not the keyboard's
         while the bar has it, and shows the match as its selection. */
      t.focus({preventScroll: true});
      t.setSelectionRange(m.a, m.b);
      scrollField(t, m.a);
      return;
    }
    if(hl) cur.add(m.r);
    else { var s = getSelection(); s.removeAllRanges(); s.addRange(m.r); }
    var rect = m.r.getBoundingClientRect();
    if(rect.top < 40 || rect.bottom > innerHeight - 40){
      scrollBy({top: rect.top - innerHeight / 2 + rect.height / 2});
    }
  }

  /* A text field scrolls itself and says nowhere where a character is:
     a copy of its text up to `pos`, laid out the same, measures it. */
  function scrollField(t, pos){
    var cs = getComputedStyle(t), d = document.createElement('div');
    ['font', 'letterSpacing', 'tabSize', 'padding', 'borderWidth', 'boxSizing',
     'textTransform', 'wordSpacing', 'direction'].forEach(function(k){ d.style[k] = cs[k]; });
    d.style.position = 'absolute'; d.style.visibility = 'hidden'; d.style.top = '0';
    d.style.whiteSpace = 'pre-wrap'; d.style.overflowWrap = 'break-word';
    d.style.width = t.clientWidth + 'px';
    d.textContent = t.value.slice(0, pos);
    var mark = document.createElement('span');
    mark.textContent = '\u200b';
    d.appendChild(mark);
    document.body.appendChild(d);
    var y = mark.offsetTop;
    d.remove();
    if(y < t.scrollTop + 40 || y > t.scrollTop + t.clientHeight - 40){
      t.scrollTop = y - t.clientHeight / 2;
    }
  }

  function report(){
    if(!query) return '';
    return (at + 1) + ',' + matches.length;
  }

  window.__hylkiFind = function(q){
    query = fold(q || '');
    search();
    at = pick(1, null);
    show();
    return report();
  };

  window.__hylkiFindStep = function(dir){
    var last = matches[at];
    search();
    at = pick(dir, last);
    show();
    return report();
  };

  /* The bar closed. With `select` the keyboard is coming back to the
     text: the current match is selected for it. */
  window.__hylkiFindEnd = function(select){
    var m = matches[at], t = field();
    if(hl){ all.clear(); cur.clear(); }
    query = ''; matches = []; at = -1;
    if(!select) return;
    if(t){
      t.focus();
      if(m) t.setSelectionRange(m.a, m.b);
      return;
    }
    var b = document.body;
    if(!b || !b.isContentEditable) return;
    var s = getSelection();
    var keep = m ? m.r : (s.rangeCount && b.contains(s.anchorNode) ? s.getRangeAt(0).cloneRange() : null);
    b.focus();
    if(!keep){ keep = document.createRange(); keep.setStart(b, 0); keep.collapse(true); }
    s.removeAllRanges(); s.addRange(keep);
  };
})();
