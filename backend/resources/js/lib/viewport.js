import { useEffect, useState } from 'react';

// True bila lebar viewport <= maxWidth (matchMedia, tanpa polling).
export function useViewportAtMost(maxWidth) {
    const query = `(max-width: ${maxWidth}px)`;
    const [matches, setMatches] = useState(
        () => typeof window !== 'undefined'
            && window.matchMedia(query).matches);
    useEffect(() => {
        const mql = window.matchMedia(query);
        const onChange = (e) => setMatches(e.matches);
        setMatches(mql.matches);
        mql.addEventListener('change', onChange);
        return () => mql.removeEventListener('change', onChange);
    }, [query]);
    return matches;
}
