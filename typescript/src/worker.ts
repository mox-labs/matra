/** The worker an `Engine` runs in, in a browser. */
import { serve, type Request } from './serve.ts';

const answer = serve((reply) => postMessage(reply));
onmessage = ({ data }: MessageEvent<Request>) => answer(data);
