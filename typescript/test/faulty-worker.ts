/** `src/worker.ts` around faults.ts. */
import { serve, type Request } from '../../target/wasm-debug/src/serve.ts';
import { faulty } from './faults.ts';

const load = new URL(import.meta.url).searchParams.get('load');
const answer = serve((reply) => postMessage(reply), faulty(load));
onmessage = ({ data }: MessageEvent<Request>) => answer(data);
