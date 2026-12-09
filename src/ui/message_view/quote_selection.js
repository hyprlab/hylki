/* The text selected in a message's body frame, as the HTML a reply quotes
   (#775): paragraphs, lists, links, tables and emphasis, and nothing of how
   the mail was laid out or colored. What is on screen has been recolored
   for dark mode and had its pictures rerouted, so it is written out afresh
   rather than cloned. Text that does not show (a preheader, the folded
   quote) is not selected as far as anyone can see, and is left out. */
window.__hylkiQuoteHtml=function(f){
  var d=f.contentDocument,w=f.contentWindow,g=d&&d.getSelection();
  if(!g||!g.rangeCount||g.isCollapsed)return '';
  var r=g.getRangeAt(0),body=d.body;
  var KEEP=/^(P|DIV|BR|HR|UL|OL|LI|DL|DT|DD|BLOCKQUOTE|PRE|CODE|TABLE|CAPTION|THEAD|TBODY|TFOOT|TR|TD|TH|H[1-6]|A|SUB|SUP)$/;
  var DROP=/^(STYLE|SCRIPT|HEAD|TITLE|META|LINK|TEMPLATE|NOSCRIPT|IMG|SVG|PICTURE|VIDEO|AUDIO|OBJECT|IFRAME|INPUT|SELECT|TEXTAREA)$/i;
  var GRID=/^(TABLE|THEAD|TBODY|TFOOT|TR)$/;
  var PRE='white-space:pre-wrap';
  function css(e){return w.getComputedStyle(e);}
  function isPre(c){return /^(pre|break)/.test(c.whiteSpace);}
  /* Gmail and others indent with a borderless blockquote: not a quote. */
  function quotes(e){return e.matches('blockquote:not([style*="border: none"])');}
  function hidden(e,c){
    return c.display==='none'||c.opacity==='0'
      ||(c.overflowY==='hidden'&&c.display!=='inline'&&e.getBoundingClientRect().height<1);}
  function wrap(tag,nodes){var e=d.createElement(tag);nodes.forEach(function(n){e.appendChild(n);});return e;}
  function link(to,e){var h=e.getAttribute('href');if(h)to.setAttribute('href',h);}
  function number(li){var n=li.parentNode.start;
    for(var p=li.previousElementSibling;p;p=p.previousElementSibling)if(p.tagName==='LI')n++;
    return n;}
  function text(n,out,st){
    var t=n.data,p=n.parentNode;
    if(n===r.endContainer)t=t.slice(0,r.endOffset);
    if(n===r.startContainer)t=t.slice(r.startOffset);
    if(!t)return;
    var c=css(p),ink=/\S/.test(t);
    if(c.visibility!=='visible'||parseFloat(c.fontSize)===0)return;
    if(!ink&&/^(UL|OL|DL|TABLE|THEAD|TBODY|TFOOT|TR)$/.test(p.tagName))return;
    var ns=[];
    if(st.pre&&isPre(c))t.split('\n').forEach(function(l,i){
      if(i)ns.push(d.createElement('br'));
      if(l)ns.push(d.createTextNode(l));});
    else ns.push(d.createTextNode(t.replace(/[ \t\r\n]+/g,' ')));
    if(ink){
      if(st.s)ns=[wrap('s',ns)];
      if(st.u&&!st.a)ns=[wrap('u',ns)];
      if(c.fontStyle!=='normal')ns=[wrap('i',ns)];
      if(+c.fontWeight>=600&&!st.head)ns=[wrap('b',ns)];
    }
    ns.forEach(function(x){out.appendChild(x);});}
  function walk(n,out,st){
    if(!r.intersectsNode(n))return;
    if(n.nodeType===3){text(n,out,st);return;}
    if(n.nodeType!==1||DROP.test(n.tagName))return;
    var c=css(n);if(hidden(n,c))return;
    var tag=n.tagName,pre=isPre(c);
    if(tag==='BLOCKQUOTE'&&!quotes(n))tag='DIV';
    if(tag==='PRE'&&!pre)tag='DIV';
    if(!KEEP.test(tag))tag=/^inline|^contents|^ruby/.test(c.display)?'':'DIV';
    if(!tag&&pre&&!st.pre)tag='SPAN';
    var deco=c.textDecorationLine||'';
    var sub={pre:st.pre||pre,a:st.a||tag==='A',head:st.head||/^(H[1-6]|TH)$/.test(tag),
      u:st.u||/underline/.test(deco),s:st.s||/line-through/.test(deco)};
    var to=tag?d.createElement(tag):out;
    if(tag==='BR'||tag==='HR'){out.appendChild(to);return;}
    for(var k=n.firstChild;k;k=k.nextSibling)walk(k,to,sub);
    if(!tag)return;
    var cell=tag==='TD'||tag==='TH';
    if(!to.firstChild&&!cell)return;
    if(pre&&!st.pre&&tag!=='PRE')to.setAttribute('style',PRE);
    if(n.getAttribute('dir'))to.setAttribute('dir',n.getAttribute('dir'));
    if(tag==='A')link(to,n);
    if(cell)['colspan','rowspan'].forEach(function(a){if(n.hasAttribute(a))to.setAttribute(a,n.getAttribute(a));});
    /* A list quoted from its third item still counts from three. */
    if(tag==='LI'&&n.parentNode.tagName==='OL'&&!out._first)out._first=number(n);
    if(tag==='OL'&&to._first>1)to.setAttribute('start',to._first);
    out.appendChild(flat(to));}
  /* Scaffolding: a table of one column, a block around a single block. */
  function flat(e){
    if(e.tagName==='TABLE'&&!e.querySelector('td+td,td+th,th+td,th+th')){
      var box=d.createElement('div');
      Array.prototype.forEach.call(e.querySelectorAll('caption,td,th'),function(c){
        if(!c.firstChild)return;
        var b=d.createElement('div');while(c.firstChild)b.appendChild(c.firstChild);
        box.appendChild(flat(b));});
      e=box;}
    while(e.tagName==='DIV'&&!e.attributes.length&&e.childNodes.length===1
      &&/^(DIV|P|UL|OL|TABLE|BLOCKQUOTE|PRE|H[1-6])$/.test(e.firstChild.nodeName))e=e.firstChild;
    return e;}
  var top=r.commonAncestorContainer;
  if(top.nodeType!==1)top=top.parentNode;
  if(!body.contains(top))top=body;
  var st={pre:isPre(css(top)),a:!!top.closest('a'),head:false,u:false,s:false};
  for(var e=top;e&&e.nodeType===1;e=e.parentNode){var l=css(e).textDecorationLine||'';
    if(/underline/.test(l))st.u=true;if(/line-through/.test(l))st.s=true;}
  var out=d.createElement('div');
  for(var k=top.firstChild;k;k=k.nextSibling)walk(k,out,st);
  if(!out.textContent.trim())return '';
  /* What the selection sits inside and cannot be read without: its list or
     table, its link, and the quotes it is in, or an earlier message's words
     would pass for this sender's. */
  var grid=true;
  for(e=top;e&&e!==body&&e.nodeType===1;e=e.parentNode){
    var tag=e.tagName,in_=null;
    if((tag==='UL'||tag==='OL')&&e===top)in_=tag;
    else if(grid&&GRID.test(tag))in_=tag;
    else if(tag==='A'||tag==='CODE'||(tag==='BLOCKQUOTE'&&quotes(e)))in_=tag;
    if(tag==='TABLE'||!GRID.test(tag))grid=false;
    if(!in_)continue;
    var box=wrap(in_,Array.prototype.slice.call(out.childNodes));
    if(in_==='A')link(box,e);
    if(in_==='OL'&&out._first>1)box.setAttribute('start',out._first);
    out.appendChild(flat(box));}
  if(st.pre)out.setAttribute('style',PRE);
  return st.pre?out.outerHTML:out.innerHTML;};
