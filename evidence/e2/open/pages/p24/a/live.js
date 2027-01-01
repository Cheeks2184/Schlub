(()=>{const q=s=>document.querySelector(s),feed=JSON.parse(q("#feed").textContent),list=q("#list"),count=()=>{q(".lb-Count").textContent=list.children.length+" updates"};
// the feed service announces new posts shortly after the page has loaded
setTimeout(()=>{q("#fresh").innerHTML=`<button type="button" class="lb-New">${feed.new.length} new updates</button>`;q(".lb-New").onclick=()=>{list.insertAdjacentHTML("afterbegin",feed.new.join(""));q("#fresh").innerHTML="";count()}},900);
q("#onlyKey").onchange=e=>list.classList.toggle("only-key",e.target.checked);
q("#older").onclick=e=>{const b=e.target;b.disabled=!0;b.textContent="Loading...";setTimeout(()=>{list.insertAdjacentHTML("beforeend",feed.older.join(""));b.remove();count()},800)};
q(".c-Listen").onclick=e=>{const on=e.target.getAttribute("aria-pressed")!=="true";e.target.setAttribute("aria-pressed",on);e.target.textContent=on?"Stop":"Listen live"};
list.addEventListener("click",e=>{const b=e.target.closest(".lb-Share");if(!b)return;const u=location.href.split("#")[0]+"#"+b.closest(".lb-Post").id;navigator.clipboard&&navigator.clipboard.writeText(u).catch(()=>{});b.textContent="Link copied"})})();