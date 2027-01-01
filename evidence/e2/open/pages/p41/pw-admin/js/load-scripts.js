/* common.js, inline-edit-post.js (joined) */
(function(d){
var $=function(s,r){return (r||d).querySelector(s);},$$=function(s,r){return [].slice.call((r||d).querySelectorAll(s));},list=$('#the-list'),last=null;
var total=function(){return $$('tr.hentry',list).length;};
function show(){var st=$('.subsubsub .current').dataset.status,cat=$('#cat').value,q=$('#post-search-input').value.trim().toLowerCase(),n=0;
	$$('tr.hentry',list).forEach(function(r){var ok=(!st||r.className.indexOf('status-'+st)>-1)&&(!cat||$('.categories',r).textContent===cat)&&(!q||$('.row-title',r).textContent.toLowerCase().indexOf(q)>-1);r.style.display=ok?'':'none';if(ok)n++;});
	var e=$('.no-items',list);if(e)e.remove();if(!n)list.insertAdjacentHTML('beforeend','<tr class="no-items"><td colspan="7">No posts found.</td></tr>');
	$$('.displaying-num').forEach(function(x){x.textContent=n+(n===1?' item':' items');});}
function counts(){$$('.subsubsub a').forEach(function(a){var s=a.dataset.status;$('.count',a).textContent='('+(s?$$('tr.status-'+s,list).length:total())+')';});}
function msg(h){$('#messages').innerHTML='<div class="notice notice-success"><p>'+h+'</p></div>';}
function bin(rows){last=rows.map(function(r){return [r,r.nextElementSibling];});rows.forEach(function(r){r.remove();});counts();show();msg(rows.length+(rows.length===1?' post':' posts')+' moved to the bin. <a href="#" id="undo">Undo</a>');}
$$('tr.status-published',list).forEach(function(r){r.classList.add('status-publish');});
d.addEventListener('click',function(e){var t=e.target;
	if(t.closest('.notice-dismiss')){t.closest('.notice').remove();return;}
	var tab=t.closest('.subsubsub a');if(tab){e.preventDefault();$('.subsubsub .current').classList.remove('current');tab.classList.add('current');show();return;}
	if(t.classList.contains('submitdelete')){e.preventDefault();var r=t.closest('tr');r.style.background='#faafaa';setTimeout(function(){bin([r]);},350);return;}
	if(t.id==='undo'){e.preventDefault();last.slice().reverse().forEach(function(x){x[0].style.background='';list.insertBefore(x[0],x[1]&&x[1].parentNode===list?x[1]:null);});counts();show();msg(last.length+(last.length===1?' post':' posts')+' brought back.');return;}
	if(t.id==='collapse-button'){d.body.classList.toggle('folded');return;}
	if(t.classList.contains('editinline')){closeEdit();var row=t.closest('tr'),ed=$('#inline-edit');$('.ptitle',ed).value=$('.row-title',row).textContent;$('select',ed).value=$('.categories',row).textContent;$('[name=comment_status]',ed).checked=true;row.style.display='none';list.insertBefore(ed,row.nextSibling);ed.row=row;$('.ptitle',ed).focus();return;}
	if(t.classList.contains('cancel')){closeEdit();return;}
	if(t.classList.contains('save')){var x=$('#inline-edit');$('.spinner',x).classList.add('is-active');setTimeout(function(){$('.row-title',x.row).textContent=$('.ptitle',x).value;$('.categories',x.row).textContent=$('select',x).value;$('.spinner',x).classList.remove('is-active');closeEdit();},700);}
});
function closeEdit(){var x=$('#inline-edit');if(x.row){x.row.style.display='';x.row=null;$('#inlineedit').appendChild(x);}}
$('#cb-select-all-1').addEventListener('change',function(){var c=this.checked;$$('input[name="post[]"]',list).forEach(function(i){i.checked=c&&i.closest('tr').style.display!=='none';});});
$('#posts-filter').addEventListener('submit',function(e){e.preventDefault();var b=e.submitter,i=b&&b.id;if(i==='doaction'||i==='doaction2'){var a=$(i==='doaction'?'#bulk-action-selector-top':'#bulk-action-selector-bottom').value,s=$$('input[name="post[]"]:checked',list).map(function(c){return c.closest('tr');});if(a==='-1'||!s.length){msg('Please select at least one post and what to do with it.');return;}
	setTimeout(function(){if(a==='trash')bin(s);else{s.forEach(function(r){r.className=r.className.replace(/status-\w+/g,'')+' status-draft';var p=$('.post-state',r);if(p)p.textContent='Draft';else $('strong',r).insertAdjacentHTML('beforeend',' — <span class="post-state">Draft</span>');$('.date',r).innerHTML='Draft<br>Last changed just now';$('input',r).checked=false;});counts();show();msg(s.length+(s.length===1?' post is now a draft.':' posts are now drafts.'));}},400);return;}
	show();});
})(document);
