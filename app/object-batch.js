// Batch layout is local to one dialog. Only an immutable list of confirmed
// tile coordinates crosses the bridge. Selecting a cell never creates an item.
window.CTWObjectBatch=(()=>{
  const LIMIT=16;
  const modes=[
    ['free','自由点选',[[3,5],[13,3],[8,13]]],
    ['horizontal','横排',[[3,8],[8,8],[13,8]]],
    ['vertical','竖排',[[8,3],[8,8],[8,13]]],
    ['grid','方阵',[[4,4],[12,4],[4,12],[12,12]]],
    ['diagonal','斜排',[[3,3],[8,8],[13,13]]]
  ];
  const step={right:[1,0],left:[-1,0],down:[0,1],up:[0,-1],se:[1,1],sw:[-1,1],ne:[1,-1],nw:[-1,-1]};
  const arrows=[['se','右下'],['sw','左下'],['ne','右上'],['nw','左上']];
  const choices={horizontal:[['right','向右'],['left','向左']],vertical:[['down','向下'],['up','向上']],grid:arrows,diagonal:arrows};
  const same=(a,b)=>a&&b&&a.col===b.col&&a.row===b.row;
  const copy=points=>points.map(({col,row})=>({col,row}));
  const pointKey=p=>p.col+','+p.row;

  function form(maps){
    const options=modes.map(([key,title,dots])=>
      '<button type="button" data-batch-mode="'+key+'" aria-pressed="'+(key==='free')+'">'+
      '<svg viewBox="0 0 16 16" aria-hidden="true">'+dots.map(([x,y])=>'<circle cx="'+x+'" cy="'+y+'" r="1.75"/>').join('')+'</svg>'+title+'</button>').join('');
    return '<div class="bp-head"><div class="bp-modes" role="group" aria-label="落点布局">'+options+'</div>'+
      '<div class="bp-history"><button type="button" class="textbtn" data-batch-undo title="撤销上一次选点操作">撤销</button>'+
      '<button type="button" class="textbtn" data-batch-clear>清空</button></div>'+
      '<button type="button" class="textbtn" data-batch-convert hidden>转为自由点</button></div>'+
      '<div class="bp-guide help"><span data-batch-guide></span><span class="bp-legend">'+
        '<span>已有对象</span><span>已选</span><span>冲突</span></span></div>'+maps+
      '<div class="bp-points"><span data-batch-count class="mono"></span><div class="bp-chips" role="group" aria-label="点击编号定位落点"></div></div>'+
      '<div class="bp-settings">'+
        '<span class="bp-active" data-batch-active>坐标</span>'+
        '<label>列<input type="number" id="entity-col" min="0" step="1" placeholder="X"></label>'+
        '<label>行<input type="number" id="entity-row" min="0" step="1" placeholder="Y"></label>'+
        '<div class="bp-manual">'+
          '<button type="button" class="btn small soft" data-batch-add>添加坐标</button>'+
          '<button type="button" class="btn small" data-batch-move>移动此点</button>'+
          '<button type="button" class="btn small" data-batch-remove>移除此点</button>'+
          '<button type="button" class="textbtn" data-batch-ground>全部贴地</button>'+
        '</div>'+
        '<div class="bp-pattern" hidden>'+
          '<label>数量<input type="number" id="entity-count" min="1" max="16" step="1" value="4"></label>'+
          '<label>间距<input type="number" id="entity-spacing" min="1" max="12" step="1" value="2"></label>'+
          '<label>方向<select data-batch-direction></select></label>'+
        '</div>'+
      '</div>';
  }

  function mount({popup,button,map,seed,paint,problem,valid,floor,cursor,canvas,zoom}) {
    const q=s=>popup.querySelector(s),buttons=[...popup.querySelectorAll('[data-batch-mode]')];
    const field=k=>q('[data-batch-'+k+']');
    const x=q('#entity-col'),y=q('#entity-row'),direction=field('direction');
    const count=q('#entity-count'),spacing=q('#entity-spacing');
    const chips=q('.bp-chips'),note=q('[data-placement-note]'),buttonLabel=button.textContent;
    let mode='free',points=[],active=-1,history=[],drag=null,cache=null;
    let anchor=valid(seed)?{col:seed.col,row:seed.row}:null;
    let focus=anchor||{col:Math.floor(map.width/2),row:Math.floor(map.height/2)};
    const free=()=>mode==='free';
    const coords=()=>({col:x.valueAsNumber,row:y.valueAsNumber});
    const typed=()=>x.value!==''||y.value!==''||x.validity.badInput||y.validity.badInput;
    const dirty=()=>free()&&(active>=0?!same(coords(),points[active]):typed());
    const blocked=()=>x.disabled||!popup.isConnected;
    const input=(p)=>{x.value=p?.col??'';y.value=p?.row??'';};
    const warn=message=>{note.textContent=message;note.toggleAttribute('data-invalid',true);};
    const oldState=()=>({points:copy(points),active});
    const remember=()=>{if(history.length>=64)history.shift();history.push(oldState());};
    function pick(i,center=true){
      active=i;
      const p=points[i];
      input(p);
      if(p&&center)focus=p;
      paint();
    }
    function remove(i,center=true){
      if(i<0||!points[i])return;
      remember();
      points.splice(i,1);
      const next=i===active?Math.min(i,points.length-1):active-(i<active?1:0);
      pick(next,center);
    }
    function undo(){
      if(blocked()||!free())return;
      if(!dirty()&&history.length)({points,active}=history.pop());
      pick(active);
    }
    function checkChange(p,i){
      if(!valid(p))return '请输入地图范围内的整数坐标';
      const reason=problem(p);
      if(reason)return '('+p.col+', '+p.row+') '+reason+(reason.includes('请选择')?'':'，请选择空格');
      if(points.some((v,k)=>k!==i&&same(v,p)))return '这个位置已选中，请换一个空格';
      if(i<0&&points.length>=LIMIT)return '一次最多 16 个落点，请先取消一个';
      return '';
    }
    function commit(p,i,center=true){
      const why=checkChange(p,i);
      if(why){paint();warn(why);return;}
      if(i>=0&&same(points[i],p))return pick(i,center);
      remember();
      const index=i<0?points.length:i;
      points[index]={col:p.col,row:p.row};
      pick(index,center);
    }
    function setMode(next){
      if(blocked()||!modes.some(v=>v[0]===next))return;
      if(!free())anchor=coords();
      const manual=next==='free';
      if(free()&&!manual&&points[active])anchor=points[active];
      mode=next;
      drag=null;
      popup.dataset.batchLayout=mode;
      buttons.forEach(b=>b.setAttribute('aria-pressed',String(mode===b.dataset.batchMode)));
      q('.bp-history').hidden=q('.bp-points').hidden=q('.bp-manual').hidden=!manual;
      field('convert').hidden=q('.bp-pattern').hidden=manual;
      field('guide').textContent=manual?'两张图都能选点。点击添加，再点取消，拖动移位，右键定位放大图。':
        '点击地图设置起点，用方向键微调。转为自由点后可逐个调整。';
      if(!manual){
        direction.replaceChildren(...choices[mode].map(([value,text])=>new Option(text,value)));
        input(anchor);
        if(valid(anchor))focus=anchor;
        paint();
      }else pick(active);
    }
    function plan(){
      if(free()){
        const draft=copy(points);
        if(drag?.to)draft[drag.index]=drag.to;
        return {points:draft,spacing:1,active:drag?.to?drag.index:active,focus,
          message:dirty()?(valid(coords())?'坐标已编辑，请添加或移动此点':'请输入地图范围内的整数坐标'):
            !draft.length?'请选择落点':'',editing:!!drag?.to};
      }
      const p=coords(),n=count.valueAsNumber,d=spacing.valueAsNumber;
      let message='';
      if(!valid(p))message=typed()?'起点越界或坐标无效':'请选择起点';
      else if(!Number.isInteger(n)||n<1||n>LIMIT||!Number.isInteger(d)||d<1||d>12)
        message='数量须为 1～16，间距须为 1～12';
      const [dx,dy]=step[direction.value];
      const side=Math.ceil(Math.sqrt(n));
      const result=message?[]:Array.from({length:n},(_,i)=>({
        col:p.col+dx*d*(mode==='grid'?i%side:i),
        row:p.row+dy*d*(mode==='grid'?Math.floor(i/side):i)
      }));
      return {points:result,spacing:d,active:0,focus:valid(p)?p:focus,message};
    }
    // A direct click toggles a point. Arrow keys and the offset controls
    // move the active point without changing the order of the batch.
    function click(p,fromZoom){
      if(blocked())return;
      if(!free())return move(p);
      if(!fromZoom)focus=p;
      const i=points.findIndex(v=>same(p,v));
      if(i>=0)remove(i,false);
      else commit(p,-1,!fromZoom);
    }
    function move(p){
      if(blocked()||!valid(p))return;
      if(!free()){
        input(p);focus=p;paint();
      }else if(active>=0)commit(p,active);
      else {focus=p;paint();}
    }
    function current(){
      return free()?points[active]:coords();
    }
    function render(snapshot,issues,floors,message,acknowledged=true){
      const list=snapshot.points,n=list.length,manual=free(),lock=blocked();
      cache=message||snapshot.editing||!acknowledged||!n?null:{col:list[0].col,row:list[0].row,count:n,
        spacing:snapshot.spacing,points:copy(list)};
      const text=buttonLabel+(n?' · '+n+' 个':'');
      if(button.textContent!==text)button.textContent=text;
      if(!lock)button.disabled=!cache;
      buttons.forEach(b=>b.disabled=lock);
      field('active').textContent=manual?(active<0?'坐标':'第 '+(active+1)+' 点'):'起点';
      if(!manual){
        field('convert').disabled=lock||!n||!list.every(valid);
        return;
      }
      field('count').textContent='落点 '+points.length+' / '+LIMIT;
      const draft=dirty(),p=coords();
      field('clear').disabled=lock||!points.length;
      field('undo').disabled=lock||(!history.length&&!draft);
      field('add').disabled=lock||!draft||!valid(p)||points.length>=LIMIT;
      field('move').disabled=lock||!draft||!valid(p)||active<0;
      field('remove').disabled=lock||active<0;
      field('ground').disabled=lock||draft||!floors.some((b,i)=>b!=null&&b>list[i].row);
      const key=JSON.stringify([list,active,issues,lock]);
      if(chips.dataset.stamp===key)return;
      chips.dataset.stamp=key;
      const was=chips.contains(document.activeElement)?document.activeElement.dataset.batchPoint:null;
      chips.replaceChildren();
      if(!list.length)chips.textContent='选点后可点击编号定位，也可在下方输入列和行。';
      list.forEach((p,i)=>{
        const b=document.createElement('button');
        b.type='button';b.dataset.batchPoint=i;b.disabled=lock;
        b.setAttribute('aria-pressed',String(i===snapshot.active));
        b.toggleAttribute('data-conflict',!!issues[i]);
        b.title='第 '+(i+1)+' 点 · ('+p.col+', '+p.row+')'+(issues[i]?' · '+issues[i]:'');
        b.setAttribute('aria-label',b.title);
        b.textContent=String(i+1);chips.appendChild(b);
      });
      if(was!=null)chips.querySelector('[data-batch-point="'+was+'"]')?.focus({preventScroll:true});
    }

    buttons.forEach(b=>b.onclick=()=>{if(b.dataset.batchMode!==mode)setMode(b.dataset.batchMode);});
    field('undo').onclick=undo;
    field('clear').onclick=()=>{
      if(blocked()||!points.length)return;
      remember();points=[];pick(-1);
    };
    field('convert').onclick=()=>{
      if(blocked()||free())return;
      const list=plan().points;
      if(!list.length||!list.every(valid))return;
      remember();points=copy(list);active=0;setMode('free');
    };
    field('add').onclick=()=>commit(coords(),-1);
    field('move').onclick=()=>commit(coords(),active);
    field('remove').onclick=()=>remove(active);
    field('ground').onclick=()=>{
      if(blocked()||!free()||!points.length||dirty())return;
      const moved=points.map(p=>({col:p.col,row:floor(p)??p.row}));
      if(new Set(moved.map(pointKey)).size!==moved.length)return warn('贴地后会有落点重叠，已保留原位置');
      if(!points.some((p,i)=>!same(p,moved[i])))return;
      remember();points=moved;pick(active);
    };
    chips.onclick=e=>{
      const b=e.target.closest('[data-batch-point]');
      if(b&&!blocked())pick(Number(b.dataset.batchPoint));
    };
    popup.addEventListener('keydown',e=>{
      if(blocked()||!free()||e.target.matches('input,select'))return;
      if((e.ctrlKey||e.metaKey)&&e.key.toLowerCase()==='z'){
        e.stopPropagation();e.preventDefault();undo();
      }else if(e.key==='Delete'&&active>=0){
        e.stopPropagation();e.preventDefault();remove(active);
      }
    },true);
    for(const node of [x,y]){
      node.addEventListener('keydown',e=>{
        if(e.key!=='Enter'||!free())return;
        e.preventDefault();e.stopPropagation();
        if(dirty())commit(coords(),active);
      });
    }
    // Keep the 13x13 lens still while selecting several neighbouring tiles.
    // A drag changes one coordinate on release, never during pointer movement.
    for(const view of [canvas,zoom]){
      let ignoreClick=false;
      view.addEventListener('contextmenu',e=>{
        if(!free())return;
        e.preventDefault();
        if(blocked())return;
        const at=cursor(e);
        if(at){focus={col:at[0],row:at[1]};paint();}
      });
      view.addEventListener('pointerdown',e=>{
        ignoreClick=false;
        if(blocked()||!free()||e.button!==0||!e.isPrimary)return;
        const at=cursor(e);
        if(!at)return;
        const index=points.findIndex(p=>p.col===at[0]&&p.row===at[1]);
        if(index<0)return;
        drag={index,pointer:e.pointerId,view,to:null};
        view.setPointerCapture(e.pointerId);
      });
      view.addEventListener('pointermove',e=>{
        if(!drag||drag.view!==view||drag.pointer!==e.pointerId||blocked())return;
        const at=cursor(e);
        if(!at)return;
        const to={col:at[0],row:at[1]};
        if(same(to,drag.to||points[drag.index]))return;
        drag.to=to;paint();
      });
      view.addEventListener('pointerup',e=>{
        if(!drag||drag.view!==view||drag.pointer!==e.pointerId)return;
        const finished=drag;drag=null;
        if(!finished.to)return;
        ignoreClick=true;
        const at=cursor(e);
        if(!blocked()&&at)commit({col:at[0],row:at[1]},finished.index,view===canvas);
        else paint();
      });
      view.addEventListener('lostpointercapture',e=>{
        if(drag&&drag.pointer===e.pointerId){drag=null;paint();}
      });
      view.addEventListener('click',e=>{
        if(ignoreClick){ignoreClick=false;e.preventDefault();e.stopImmediatePropagation();}
      },true);
    }
    return {
      start:()=>setMode('free'),plan,render,current,click,move,free,
      payload:()=>cache?{...cache,points:copy(cache.points)}:null
    };
  }
  return {form,mount};
})();
