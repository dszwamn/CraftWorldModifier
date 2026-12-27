// Request local, name-matched thumbnails only for visible rows. A missing
// mapping leaves the existing vector artwork in place, including for mods.
window.CTWItemIcons=({invoke,escape,fallback})=>{
  const images=new Map(),viewport=new Set(),queue=new Set(),pending=new Set();
  const selector='[data-item-art]',cap=512,bytesLimit=16*1024*1024;
  let bytes=0,busy=false,scheduled=false,revision=0,preview=null;
  const good=src=>typeof src==='string'&&src.length<=100000&&/^data:image\/png;base64,iVBORw0KGgo[A-Za-z0-9+/]+=*$/.test(src);
  const remember=(key,src)=>{
    bytes-=images.get(key)?.length||0;
    images.delete(key);images.set(key,src);bytes+=src?.length||0;
    while(images.size>cap||bytes>bytesLimit){
      const oldest=images.keys().next().value;
      bytes-=images.get(oldest)?.length||0;images.delete(oldest);
    }
  };
  function show(node,src){
    const old=node.shadowRoot?.firstElementChild;
    if(!src){
      if(node.shadowRoot&&old?.tagName!=='SLOT')node.shadowRoot.replaceChildren(document.createElement('slot'));
      return;
    }
    if(old?.tagName==='IMG'&&old.src===src)return;
    // The renderer compares row HTML before replacing it. Updating only the
    // shadow tree preserves focus, scroll position and pending quantity edits.
    const root=node.shadowRoot||node.attachShadow({mode:'open'});
    const img=new Image();
    img.alt='';img.draggable=false;img.decoding='async';
    img.style.cssText='display:block;width:100%;height:100%;object-fit:contain;image-rendering:pixelated;pointer-events:none';
    img.onerror=()=>{if(img.parentNode===root)root.replaceChildren(document.createElement('slot'));};
    img.src=src;root.replaceChildren(img);
  }
  function request(node){
    const key=node.dataset.itemArt;
    if(!key||!node.isConnected)return;
    if(images.has(key)){
      const src=images.get(key);remember(key,src);show(node,src);
    }else if(!pending.has(key)){queue.add(key);schedule();}
  }
  function schedule(){
    if(scheduled||busy||!queue.size)return;
    scheduled=true;
    requestAnimationFrame(()=>{scheduled=false;void drain();});
  }
  async function drain(){
    if(busy||!queue.size)return;
    const current=new Set([...viewport].filter(n=>n.isConnected).map(n=>n.dataset.itemArt));
    const names=[];
    for(const key of queue){
      queue.delete(key);
      if(!current.has(key)||images.has(key)||pending.has(key))continue;
      names.push(key);pending.add(key);
      if(names.length===48)break;
    }
    if(!names.length)return;
    busy=true;
    const generation=revision;
    try{
      const response=await invoke('item_icons',{names});
      if(generation!==revision||response?.ok!==true||!response.icons)return;
      for(const key of names){
        const value=response.icons[key];
        remember(key,good(value)?value:null);
      }
      for(const node of viewport)if(node.isConnected&&pending.has(node.dataset.itemArt))
        show(node,images.get(node.dataset.itemArt));
    }catch(_){/* Artwork must never block inventory interaction. */}
    finally{
      pending.clear();busy=false;
      if(generation!==revision)for(const n of viewport)request(n);
      schedule();
    }
  }
  const observer=new IntersectionObserver(entries=>{
    for(const {target,isIntersecting} of entries){
      if(isIntersecting&&target.isConnected){viewport.add(target);request(target);}
      else{viewport.delete(target);show(target,null);}
    }
  },{rootMargin:'90px 0px'});
  function visit(root,fn){
    if(root.nodeType!==1)return;
    if(root.matches(selector))fn(root);
    for(const n of root.querySelectorAll(selector))fn(n);
  }
  const watch=new MutationObserver(changes=>{
    for(const change of changes){
      for(const root of change.removedNodes)visit(root,n=>{
        if(!n.isConnected){observer.unobserve(n);viewport.delete(n);}
      });
      for(const root of change.addedNodes)visit(root,n=>{
        if(n.isConnected)observer.observe(n);
      });
    }
    if(preview&&!preview.owner.isConnected)preview.modal.close();
  });
  const ready=()=>{
    const main=document.getElementById('main');
    if(!main)return;
    watch.observe(main,{childList:true,subtree:true});
    visit(main,n=>observer.observe(n));
  };
  if(document.readyState==='loading')document.addEventListener('DOMContentLoaded',ready,{once:true});
  else ready();
  function open(owner){
    if(preview)return;
    const modal=document.createElement('dialog'),key=owner.dataset.itemArt;
    modal.className='item-image-dialog';
    modal.setAttribute('aria-labelledby','large-item-name');
    modal.innerHTML='<div class="item-image-title"><strong id="large-item-name"></strong>'+
      '<button type="button" aria-label="关闭大图" autofocus>×</button></div><div class="large-art"></div><p></p>';
    modal.querySelector('strong').textContent=owner.dataset.artLabel||key;
    modal.querySelector('p').textContent=key;
    const clone=owner.cloneNode(true);
    for(const field of ['tabindex','role','title','aria-label'])clone.removeAttribute(field);
    modal.querySelector('.large-art').append(clone);
    modal.querySelector('button').onclick=()=>modal.close();
    modal.addEventListener('click',e=>{
      if(e.target!==modal)return;
      const b=modal.getBoundingClientRect();
      if(e.clientX<b.left||e.clientX>b.right||e.clientY<b.top||e.clientY>b.bottom)modal.close();
    });
    modal.addEventListener('close',()=>{
      viewport.delete(clone);modal.remove();
      preview=null;
      if(owner.isConnected)owner.focus({preventScroll:true});
    },{once:true});
    preview={modal,owner};document.body.append(modal);modal.showModal();
    viewport.add(clone);request(clone);
  }
  for(const type of ['click','keydown'])window.addEventListener(type,e=>{
    if(type==='keydown'&&e.key!=='Enter'&&e.key!==' ')return;
    const owner=e.target.closest?.('[data-item-art][role="button"]');
    if(!owner)return;
    e.preventDefault();e.stopImmediatePropagation();open(owner);
  },true);
  function markup(id,label,index=0,interactive=true){
    const key=String(id??'').trim(),title=escape(label||key);
    const glyph=fallback(Number.isInteger(index)&&index>=0?index:0);
    if(!key)return glyph;
    if(!interactive)return glyph.replace('class="pixel-item"','class="pixel-item item-art" aria-hidden="true" data-item-art="'+escape(key)+'"');
    return glyph.replace('class="pixel-item"','class="pixel-item item-art" role="button" tabindex="0" data-item-art="'+
      escape(key)+'" data-art-label="'+title+'" aria-label="放大查看'+title+'" title="放大查看 · '+title+'"');
  }
  function reset(){
    images.clear();bytes=0;revision++;queue.clear();
    preview?.modal.close();
    for(const node of viewport){show(node,null);request(node);}
  }
  return {markup,reset};
};
