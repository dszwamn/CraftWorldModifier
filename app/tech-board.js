// Game coordinates are (research stage, lane). Array offsets always refer to
// the unfiltered source so that a search can never redirect a node edit.
window.CTWTechBoard = ({escape:esc,icon,itemPicture}) => {
  const norm=s=>String(s??'').toLowerCase();
  const ordinary=n=>!norm(n.id).startsWith('library_');
  const sequence=(rows,live)=>JSON.stringify(rows.filter(ordinary).map(n=>[
    live?n.group:n.column, live?n.index:n.row,norm(n.id)
  ]).sort((a,b)=>a[0]-b[0]||a[1]-b[1]).map(([lane,,id])=>[lane,id]));
  function matching(rows,trees){
    const source=trees.some(t=>t.source==='local')?'local':'embedded';
    const expected=sequence(rows,true);
    const same=trees.filter(t=>t.source===source&&sequence(t.nodes,false)===expected);
    return same.length===1?same[0]:null;
  }
  function model(rows,trees,live){
    const file=live?matching(rows,trees):null;
    const defs=new Map((file?.nodes||[]).map(n=>[norm(n.id),n]));
    const hasLibrary=rows.some(n=>!ordinary(n));
    const byId=new Map(), duplicate=new Set(),taken=new Set();
    const nodes=rows.map((r,i)=>{
      const id=norm(r.id), def=live?defs.get(id):r;
      // Preserve genuine gaps in the CSV. A library bonus is never a parent
      // just because it appears immediately to the left of another card.
      let x=live?r.x??(def?def.row+Number(hasLibrary):r.index):r.row;
      let y=live?r.y??r.group:r.column;
      if(!Number.isSafeInteger(y)||y<0||y>63)y=0;
      if(!Number.isSafeInteger(x)||x<0||x>1023)x=0;
      while(taken.has(x+'/'+y))x++;
      taken.add(x+'/'+y);
      const links=Array.isArray(r.parents)&&Array.isArray(r.children)?r:def;
      const n={i,x,y,id,r,live,library:!ordinary(r),level:r.level??def?.level,recipes:def?.recipes||[],
        known:Array.isArray(links?.parents)&&Array.isArray(links?.children),links,parents:[],children:[]};
      if(byId.has(id))duplicate.add(id);
      byId.set(id,n);
      return n;
    });
    for(const id of duplicate)byId.delete(id);
    for(const n of nodes)if(n.known&&byId.has(n.id)){
      for(const id of n.links.children){
        const t=byId.get(norm(id));
        if(t&&t!==n&&t.known&&t.links.parents.some(p=>norm(p)===n.id)&&!n.children.includes(t)){
          n.children.push(t);t.parents.push(n);
        }
      }
    }
    return {nodes,byId,file};
  }
  const title=n=>n.r.title||n.r.id;
  const status=n=>n.live?n.r.state_text||['锁定','可研究','已完成'][n.r.state]||'未知':'';
  const percent=n=>n.r.state===2?100:Math.min(99,Math.max(0,Math.round((Number(n.r.progress)||0)*100)));
  const details=n=>[title(n),status(n),n.r.id,...n.recipes.flatMap(r=>[r.title,r.id])];
  function card(n,match){
    const {r,i,x,y,recipes,live,library}=n;
    const art=recipes.slice(0,4).map((v,k)=>itemPicture(v.id,v.title||v.id,k,false)).join('');
    const caption=library?'<span class="tb-library">'+icon('book')+'图书馆'+(r.library_level!=null?' · Lv.'+Number(r.library_level):'')+'</span>':
      art+(recipes.length>4?'<small>+'+(recipes.length-4)+'</small>':'')||'<small>'+esc(r.id)+'</small>';
    const note=live?status(n):recipes.length+' 个配方';
    const value=live?(r.state===0?(n.level?'Lv.'+n.level:''):percent(n)+'%'):(n.level?'Lv.'+n.level:'');
    return '<button type="button" class="tech-node tb-state-'+(live?Number(r.state):'file')+(match?'':' tb-muted')+'" '+
      (match?'data-tech-node':'data-tech-context')+'="'+i+'" style="grid-column:'+(x+1)+';grid-row:'+(y+1)+'" data-tb-cell="'+i+'"'+
      ' title="'+esc([title(n),note,value,...recipes.map(v=>v.title||v.id)].filter(Boolean).join(' · '))+'" aria-pressed="false">'+
      '<span class="tb-name"><b>'+esc(title(n))+'</b>'+(live?icon(['lock','book','check'][r.state]||'info'):'')+'</span>'+
      '<span class="tb-art">'+caption+'</span><span class="tb-status"><span>'+esc(note)+'</span><span>'+esc(value)+'</span></span>'+
      (live?'<span class="tb-meter"><i style="width:'+percent(n)+'%"></i></span>':'')+'</button>';
  }
  const element=(grid,i)=>grid.querySelector('[data-tb-cell="'+i+'"]');
  function draw(grid){
    const board=grid.querySelector('.tb-board');
    if(!board||!grid.isConnected)return;
    const cells=[...board.querySelectorAll('[data-tb-cell]')].map(el=>{
      const l=el.offsetLeft,t=el.offsetTop,w=el.offsetWidth,h=el.offsetHeight;
      return {l,t,w,h,x:l+w/2,y:t+h/2};
    });
    const svg=board.firstElementChild;
    let paths='';
    for(const n of grid.techModel.nodes)for(const t of n.children){
      const a=cells[n.i],b=cells[t.i];
      const dx=Math.sign(b.x-a.x),dy=Math.sign(b.y-a.y);
      let x=a.x+dx*(a.w/2+2),y=a.y+dy*(a.h/2+2);
      const ex=b.x-dx*(b.w/2+3),ey=b.y-dy*(b.h/2+3);
      let path='M'+x+' '+y+'L'+ex+' '+ey;
      if(dx&&dy){y=a.y;path='M'+x+' '+y+'H'+ex+'V'+ey;}
      const ux=dy?0:dx,uy=dy;
      const head='M'+(ex-ux*6-uy*4)+' '+(ey-uy*6+ux*4)+'L'+ex+' '+ey+'L'+(ex-ux*6+uy*4)+' '+(ey-uy*6-ux*4);
      paths+='<g data-from="'+n.i+'" data-to="'+t.i+'" class="'+(n.live&&n.r.state===2?'done':'')+'"><path d="'+path+'"/><path d="'+head+'"/></g>';
    }
    svg.innerHTML=paths;
    mark(grid,grid.tbCurrent);
  }
  let observer=null;
  function render(grid,data,matches,current,focus){
    const selected=new Set(matches);
    grid.techModel=data;
    grid.tbCurrent=current;
    const oldScroll=grid.scrollLeft,oldTop=grid.scrollTop;
    const oldFocus=grid.contains(document.activeElement)?document.activeElement.dataset.tbCell:null;
    grid.innerHTML='<div class="tb-board"><svg class="tb-links" aria-hidden="true"></svg>'+
      data.nodes.map(n=>card(n,selected.has(n.i))).join('')+'</div>';
    grid.scrollLeft=oldScroll; grid.scrollTop=oldTop;
    observer?.disconnect();
    // WebView2 can reserve a system scrollbar even though container units
    // include its area. Use the actual content height after it appears.
    const fit=()=>{
      const board=grid.querySelector('.tb-board');
      if(!board||!grid.isConnected)return;
      const h=grid.clientHeight+'px';
      if(board.style.getPropertyValue('--tb-height')!==h)board.style.setProperty('--tb-height',h);
      draw(grid);
    };
    observer=new ResizeObserver(fit);
    observer.observe(grid);
    observer.observe(grid.firstElementChild);
    fit();
    if(oldFocus!=null)element(grid,Number(oldFocus))?.focus({preventScroll:true});
    if(focus)show(grid,current,false);
    if(grid.dataset.arranged)return;
    grid.dataset.arranged='yes';
    grid.addEventListener('wheel',event=>{
      if(event.ctrlKey||event.shiftKey||Math.abs(event.deltaX)>Math.abs(event.deltaY)||grid.scrollHeight>grid.clientHeight+2)return;
      const before=grid.scrollLeft;
      grid.scrollLeft+=event.deltaY*(event.deltaMode===1?28:1);
      if(grid.scrollLeft!==before)event.preventDefault();
    },{passive:false});
    grid.addEventListener('keydown',event=>{
      const dir={ArrowLeft:[-1,0],ArrowRight:[1,0],ArrowUp:[0,-1],ArrowDown:[0,1]}[event.key];
      const n=grid.techModel?.nodes[Number(event.target.dataset.tbCell)];
      if(!dir||!n)return;
      event.preventDefault();
      const to=grid.techModel.nodes.find(t=>t.x===n.x+dir[0]&&t.y===n.y+dir[1]);
      if(to){show(grid,to.i,true);element(grid,to.i)?.click();}
    });
    grid.closest('.tech-canvas').querySelectorAll('[data-tree-pan]').forEach(btn=>btn.addEventListener('click',()=>{
      const dir=Number(btn.dataset.treePan);
      if(dir===0)show(grid,grid.tbCurrent,true);
      else grid.scrollBy({left:dir*Math.max(170,grid.clientWidth*.8),behavior:'smooth'});
    }));
  }
  function show(grid,i,focus){
    const el=element(grid,i);
    if(!el)return;
    if(focus)el.focus({preventScroll:true});
    const rect=el.getBoundingClientRect(), area=grid.getBoundingClientRect();
    if(rect.left<area.left+2||rect.right>area.right-2)grid.scrollLeft+=rect.left-area.left-(grid.clientWidth-rect.width)/2;
    if(rect.top<area.top||rect.bottom>area.bottom)grid.scrollTop+=rect.top-area.top-(grid.clientHeight-rect.height)/2;
  }
  function mark(grid,i){
    grid.tbCurrent=i;
    const node=grid.techModel?.nodes[i];
    for(const cell of grid.querySelectorAll('[data-tb-cell]')){
      const id=Number(cell.dataset.tbCell);
      cell.classList.toggle('selected',id===i);
      cell.setAttribute('aria-pressed',String(id===i));
      cell.classList.toggle('tb-related',!!node&&(node.parents.some(n=>n.i===id)||node.children.some(n=>n.i===id)));
    }
    for(const link of grid.querySelectorAll('.tb-links g')){
      link.classList.toggle('active',Number(link.dataset.from)===i||Number(link.dataset.to)===i);
    }
  }
  function side(grid,index,detail){
    const n=grid?.techModel?.nodes[index];
    if(!n)return '';
    const neighbor=(label,items)=>'<h3>'+label+'</h3><div class="tb-neighbors">'+items.map(v=>
      '<button type="button" class="textbtn" data-tech-neighbor="'+v.i+'"><b>'+esc(title(v))+'</b><small>'+
      esc(status(v))+'</small>'+icon('chevronRight')+'</button>').join('')+'</div>';
    const lookup=items=>(items||[]).map(v=>grid.techModel.byId.get(norm(v.id))).filter(Boolean);
    const parents=n.known?n.parents:lookup(detail?.prerequisites);
    const children=n.known?n.children:lookup(detail?.next_nodes);
    const data=detail?.node,level=n.level??data?.level;
    const completed=parents.filter(v=>v.r.state===2).length;
    const condition=n.live&&parents.length?
      (n.r.state===0?(completed<parents.length?'仍有前置科技未完成。':'前置科技已完成，本局仍显示锁定。'):
        completed<parents.length?'本局已开放，以游戏当前状态为准。':''):'';
    const hint=n.library?'图书馆加成，可单独研究。':n.known?'箭头从前置科技指向后续科技。':'当前来源未提供完整连线。';
    const list=n.recipes.length?n.recipes:(data?.recipes||[]).map(id=>({id,title:id}));
    return '<p class="help" data-tech-order-status>'+hint+(level?' 开放等级 '+esc(level)+'。':'')+condition+'</p>'+
      (parents.length?neighbor('前置科技'+(n.live?' · 已完成 '+completed+' / '+parents.length:''),parents):n.known&&!n.library?'<p class="help">没有前置连线</p>':'')+
      (children.length?neighbor('后续科技',children):'')+
      (list.length?'<h3>关联配方 · '+list.length+'</h3>'+list.map((v,i)=>'<div class="tb-recipe">'+itemPicture(v.id,v.title,i)+
        '<span>'+esc(v.title||v.id)+(v.id!==v.title?'<small>'+esc(v.id)+'</small>':'')+'</span></div>').join(''):
        n.library?'':'<p class="help">没有可确认的关联配方</p>');
  }
  function release(){observer?.disconnect();observer=null;}
  return {model,details,render,mark,show,side,release};
};
