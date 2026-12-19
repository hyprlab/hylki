(function(){
  /* Text written without spaces (Chinese, Japanese, Korean particles, Thai)
     runs straight on after a link and ends it (#684); the ranges are
     src/mail/unspaced.rs's. */
  var unspaced = '\\u0E00-\\u0EFF\\u1000-\\u109F\\u1100-\\u11FF\\u1780-\\u17FF' +
    '\\u3000-\\u303F\\u3040-\\u30FF\\u3130-\\u318F\\u31F0-\\u31FF\\u3400-\\u4DBF' +
    '\\u4E00-\\u9FFF\\uAC00-\\uD7AF\\uF900-\\uFAFF\\uFF00-\\uFFEF\\u{20000}-\\u{3FFFF}';
  var urlRe = new RegExp('((?:https?://|www\\.)[^\\s<>()' + unspaced + ']+' +
    '[^\\s<>().,;:!?\'"' + unspaced + '])', 'giu');
  function hrefOf(url){ return /^www\./i.test(url) ? 'http://' + url : url; }
  function isUrl(text){
    urlRe.lastIndex = 0;
    var m = urlRe.exec(text);
    return !!m && m[0] === text;
  }
  window.__hylkiLinks = {urlRe: urlRe, hrefOf: hrefOf};

  /* A web address typed into the message becomes a link once the word is
     finished: by a space, by Return, by the caret leaving it, or by the
     message being sent. It is WebKit's own createLink, so it is a step of
     its own in the undo history and Ctrl+Z takes the link off and leaves
     the address. */

  /* Addresses whose link was taken off, by the menu or by undo: they stay
     text for as long as the message is open. */
  var refused = new Set();
  /* How far past its address the caret was when each link was made. */
  var made = new Map();
  /* The links whose text is their own address: that text can be edited,
     and the link goes where it then says. */
  var own = new WeakSet();
  /* The word being typed: the last place in it a character went in. */
  var typing = null;
  var busy = false, pressed = false;

  function linkOf(n){
    var el = n && (n.nodeType === 3 ? n.parentNode : n);
    return el && el.closest ? el.closest('a[href]') : null;
  }
  function isOwn(a){
    return own.has(a) || a.getAttribute('href') === hrefOf(a.textContent);
  }
  function inline(n){
    return n.nodeType === 1 && !/^(BR|IMG)$/.test(n.tagName)
      && !n.hasAttribute('data-hylki-ui') && getComputedStyle(n).display === 'inline';
  }
  /* The text node beside `n` on the same line, if nothing stands between. */
  function beside(n, next){
    var side = next ? 'nextSibling' : 'previousSibling', end = next ? 'firstChild' : 'lastChild';
    for(;;){
      while(!n[side]){
        n = n.parentNode;
        if(!n || n === document.body || !inline(n)) return null;
      }
      n = n[side];
      while(n.nodeType === 1 && inline(n) && n[end]) n = n[end];
      if(n.nodeType === 3){ if(n.length) return n; }
      else if(n.nodeType === 1 && !inline(n)) return null;
    }
  }
  /* The run of text without a space around a place in a text node: its
     pieces, its text, and where in that text the place is. */
  function wordAt(node, off){
    var from = off, to = off, n, i;
    while(from > 0 && !/\s/.test(node.data.charAt(from - 1))) from--;
    while(to < node.length && !/\s/.test(node.data.charAt(to))) to++;
    var parts = [{n: node, from: from, to: to}], at = off - from;
    for(n = node, i = from; i === 0 && (n = beside(n, false));){
      for(i = n.length; i > 0 && !/\s/.test(n.data.charAt(i - 1));) i--;
      parts.unshift({n: n, from: i, to: n.length});
      at += n.length - i;
    }
    for(n = node, i = to; i === n.length && (n = beside(n, true));){
      for(i = 0; i < n.length && !/\s/.test(n.data.charAt(i));) i++;
      parts.push({n: n, from: 0, to: i});
    }
    return {parts: parts, at: at,
      text: parts.map(function(p){ return p.n.data.slice(p.from, p.to); }).join('')};
  }
  /* The place `i` characters into the word. The end of one piece is the
     start of the next: `late` picks the second. */
  function placeIn(parts, i, late){
    for(var k = 0; k < parts.length; k++){
      var p = parts[k], len = p.to - p.from;
      if(i < len || (i === len && (!late || k === parts.length - 1))) return [p.n, p.from + i];
      i -= len;
    }
    return null;
  }
  /* Put the caret `k` characters on from the end of a link. */
  function caretAfter(a, k){
    var s = getSelection();
    s.selectAllChildren(a);
    s.collapseToEnd();
    for(; k > 0; k--) s.modify('move', 'forward', 'character');
    for(; k < 0; k++) s.modify('move', 'backward', 'character');
  }
  /* Make a link of the address in the word at a place, if it has one. */
  function linkAt(node, off){
    if(window.__hylkiPlain || !document.body.isContentEditable) return;
    if(!node || !node.isConnected || node.nodeType !== 3) return;
    if(node.parentNode.closest('pre,code')) return;
    var w = wordAt(node, Math.min(off, node.length)), m, hit = null;
    urlRe.lastIndex = 0;
    while((m = urlRe.exec(w.text)) !== null){
      /* Not the end of some other word: "shttp://", "me@www.". */
      if(!/[\p{L}\p{N}_@.\/-]$/u.test(w.text.slice(0, m.index))) hit = m;
    }
    if(!hit || refused.has(hit[0])) return;
    var url = hit[0], start = placeIn(w.parts, hit.index, true),
      end = placeIn(w.parts, hit.index + url.length, false);
    var range = document.createRange();
    range.setStart(start[0], start[1]);
    range.setEnd(end[0], end[1]);
    /* Already a link, or one written on past its end, which takes in the
       rest. One with a text of its own is left as it is. */
    for(var i = 0; i < w.parts.length; i++){
      var p = w.parts[i], a = p.from < p.to && range.intersectsNode(p.n) && linkOf(p.n);
      if(a && (!isOwn(a) || a.textContent === url)) return;
    }
    var s = getSelection();
    var inWord = function(n){ return w.parts.some(function(p){ return p.n === n; }); };
    var was = [s.anchorNode, s.anchorOffset, s.focusNode, s.focusOffset], past = null;
    if(inWord(was[0]) || inWord(was[2])){
      if(!s.isCollapsed) return;
      /* Making the link cuts the text nodes up, so the caret is put back
         by how far it was from the address. */
      var gap = document.createRange();
      var after = range.comparePoint(was[0], was[1]) > 0;
      if(after){ gap.setStart(end[0], end[1]); gap.setEnd(was[0], was[1]); }
      else{ gap.setStart(was[0], was[1]); gap.setEnd(end[0], end[1]); }
      past = (after ? 1 : -1) * gap.toString().length;
    }
    busy = true;
    s.removeAllRanges();
    s.addRange(range);
    document.execCommand('createLink', false, hrefOf(url));
    var link = linkOf(s.anchorNode.nodeType === 3 && s.anchorOffset === s.anchorNode.length
      ? s.focusNode : s.anchorNode) || linkOf(s.focusNode);
    if(link){ own.add(link); made.set(url, past === null ? 1 : Math.max(past, 0)); }
    if(past !== null && link) caretAfter(link, past);
    else if(was[0] && was[0].isConnected) s.setBaseAndExtent(was[0], was[1], was[2], was[3]);
    busy = false;
  }
  /* The last text before the caret, on this line or the one above. */
  function textBefore(){
    var s = getSelection(), n = s.focusNode;
    if(!n || !s.isCollapsed) return null;
    var tw = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
    var here = document.createRange();
    here.setStart(document.body, 0);
    here.setEnd(n, s.focusOffset);
    var at = n.nodeType === 1 ? n.childNodes[s.focusOffset] : n, t;
    if(at){ tw.currentNode = at; t = tw.previousNode(); }
    else{
      for(at = n; at.lastChild;) at = at.lastChild;
      tw.currentNode = at;
      t = at.nodeType === 3 ? at : tw.previousNode();
    }
    while(t && (!/\S/.test(t.data) || here.comparePoint(t, t.length) !== 0)) t = tw.previousNode();
    return t;
  }
  function settle(){
    var t = typing;
    typing = null;
    if(t) linkAt(t.n, t.o);
  }

  /* Deferred, all of it: a command is not run from inside another, and
     the app's own Return is one. */
  var ended = false;
  document.addEventListener('keydown', function(e){
    if(e.key !== 'Enter' || e.isComposing) return;
    var s = getSelection(), n = s.focusNode;
    if(!s.isCollapsed || !n || n.nodeType !== 3) return;
    if(!/\S$/.test(n.data.slice(0, s.focusOffset)) || ended) return;
    ended = true;
    setTimeout(function(){
      ended = false;
      typing = null;
      var t = textBefore();
      if(t) linkAt(t, t.length);
    }, 0);
  }, true);

  /* Backspace just after a link takes the link's last character, so the
     place before the caret counts as in it. */
  function linkAtCaret(){
    var s = getSelection(), n = s.focusNode;
    if(!n || !document.body.contains(n)) return null;
    var a = linkOf(n);
    if(!a && n.nodeType === 3 && s.focusOffset === 0) a = linkOf(beside(n, false));
    if(!a && n.nodeType === 1 && s.focusOffset > 0) a = linkOf(n.childNodes[s.focusOffset - 1]);
    return a;
  }
  var edited = null;
  document.addEventListener('beforeinput', function(){
    if(busy) return;
    var a = linkAtCaret();
    edited = a && isOwn(a) ? {a: a, text: a.textContent} : null;
    if(edited) own.add(a);
  }, true);
  /* A link that is its own address follows an edit of it, and is dropped
     once so much is deleted that no address is left. */
  function follow(){
    var was = edited;
    edited = null;
    if(!was || !was.a.isConnected) return;
    var text = was.a.textContent;
    if(text === was.text) return;
    if(isUrl(text)){ was.a.setAttribute('href', hrefOf(text)); return; }
    if(!text || was.text.indexOf(text) !== 0) return;
    setTimeout(function(){
      if(was.a.isConnected && was.a.textContent === text) unlink(was.a);
    }, 0);
  }
  /* Take a link off and leave its text, the caret where it was. */
  function unlink(a){
    var s = getSelection(), text = a.textContent;
    var was = [s.anchorNode, s.anchorOffset, s.focusNode, s.focusOffset];
    busy = true;
    s.selectAllChildren(a);
    document.execCommand('unlink');
    if(was[0] && was[0].isConnected && was[2].isConnected){
      s.setBaseAndExtent(was[0], was[1], was[2], was[3]);
    }else s.collapseToEnd();
    busy = false;
    return text;
  }

  document.addEventListener('input', function(e){
    if(busy) return;
    var type = e.inputType || '';
    if(/^history/.test(type)){
      edited = null;
      typing = null;
      /* Undoing or redoing a link leaves its address selected, where the
         next key would replace it. */
      setTimeout(function(){
        var s = getSelection(), text = s.toString();
        if(s.isCollapsed || !made.has(text)) return;
        if(type === 'historyUndo') refused.add(text); else refused.delete(text);
        s.collapseToEnd();
        for(var k = made.get(text); k > 0; k--) s.modify('move', 'forward', 'character');
      }, 0);
      return;
    }
    follow();
    if(!/^insert(Text|FromComposition)$/.test(type) || e.isComposing) return;
    var s = getSelection(), n = s.focusNode, o = s.focusOffset;
    if(!n || n.nodeType !== 3 || !o) return;
    if(/\S/.test(n.data.charAt(o - 1))){
      /* The space typed after the address was kept as a no-break one, as
         WebKit does at the end of a line, and stays so now that the link
         cut it off from the text before: the line could not wrap there. */
      if(o === 2 && n.data.charAt(0) === '\u00a0' && linkOf(beside(n, false))) n.replaceData(0, 1, ' ');
      typing = {n: n, o: o};
      return;
    }
    typing = null;
    setTimeout(function(){ linkAt(n, o - 1); }, 0);
  });

  /* The caret leaving the word it was typing. Not while the button is
     down: that is a selection being dragged out. */
  function left(){
    if(!typing || busy || pressed) return;
    var s = getSelection();
    if(s.focusNode === typing.n){
      var a = Math.min(s.focusOffset, typing.o), b = Math.max(s.focusOffset, typing.o);
      if(!/\s/.test(typing.n.data.slice(a, b))) return;
    }
    settle();
  }
  document.addEventListener('selectionchange', function(){
    if(typing && !busy) setTimeout(left, 0);
  });
  document.addEventListener('mousedown', function(e){ if(e.button === 0) pressed = true; }, true);
  document.addEventListener('mouseup', function(){ pressed = false; setTimeout(left, 0); }, true);
  /* For the message being sent, whose last word nothing has ended. */
  window.__hylkiLinkTyped = settle;

  /* The link the menu was opened on. */
  var ctxLink = null;
  document.addEventListener('contextmenu', function(e){ ctxLink = linkOf(e.target); }, true);
  window.__hylkiUnlink = function(){
    var a = ctxLink;
    ctxLink = null;
    if(!a || !a.isConnected) return;
    typing = null;
    refused.add(unlink(a));
  };
  /* WebKit never follows a link in text being edited: a plain click puts
     the caret in it, and Ctrl+click opens it. */
  document.addEventListener('click', function(e){
    var a = e.button === 0 && e.ctrlKey && !e.shiftKey && !e.altKey && linkOf(e.target);
    if(!a) return;
    e.preventDefault();
    try{ window.webkit.messageHandlers.hylkiLink.postMessage(a.href); }catch(_){}
  }, true);
})();
