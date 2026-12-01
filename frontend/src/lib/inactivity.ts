const IDLE_TIMEOUT = 5 * 60 * 1000;

export function watchJournalInactivity(lock: () => void) {
	let deadline = Date.now() + IDLE_TIMEOUT;
	const listeners = new AbortController();
	const options = { capture: true, passive: true, signal: listeners.signal };
	let timer = window.setTimeout(checkDeadline, IDLE_TIMEOUT);

	function stop() {
		listeners.abort();
		window.clearTimeout(timer);
	}

	function expired() {
		if (Date.now() < deadline) return false;
		stop();
		lock();
		return true;
	}

	function checkDeadline() {
		if (expired()) return;
		window.clearTimeout(timer);
		timer = window.setTimeout(checkDeadline, deadline - Date.now());
	}

	function activity(event: Event) {
		if (expired()) {
			event.stopImmediatePropagation();
			return;
		}
		if (event.isTrusted && !document.hidden) deadline = Date.now() + IDLE_TIMEOUT;
	}

	for (const type of [
		'pointerdown',
		'pointermove',
		'keydown',
		'wheel',
		'input',
		'click',
		'touchmove'
	]) {
		window.addEventListener(type, activity, options);
	}
	window.addEventListener('focus', checkDeadline, options);
	window.addEventListener('pageshow', checkDeadline, options);
	document.addEventListener('visibilitychange', checkDeadline, options);
	return stop;
}
