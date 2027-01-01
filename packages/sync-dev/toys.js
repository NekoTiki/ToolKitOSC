import { WebSocketServer } from 'ws'

export const TOYS_PORT = 12399

const vibrate = { StepCount: 20, FeatureDescriptor: '', ActuatorType: 'Vibrate' }
const rotate = { StepCount: 20, FeatureDescriptor: '', ActuatorType: 'Rotate' }

export const fakeToys = [
  { index: 0, name: 'Fake Lush', motors: [vibrate], on: true },
  { index: 1, name: 'Fake Edge', motors: [vibrate, vibrate], on: true },
  { index: 2, name: 'Fake Nora', motors: [vibrate, rotate], on: true }
].map((toy) => ({ ...toy, output: toy.motors.map(() => 0) }))

const describe = ({ index, name, motors }) => ({
  DeviceName: name,
  DeviceIndex: index,
  DeviceMessages: { ScalarCmd: motors, SensorReadCmd: [{ SensorType: 'Battery', FeatureDescriptor: '', SensorRange: [[0, 100]] }], StopDeviceCmd: {} }
})

const reply = (kind, body) => {
  switch (kind) {
    case 'RequestServerInfo':
      return { ServerInfo: { Id: body.Id, ServerName: 'Fake toys', MessageVersion: 3, MaxPingTime: 0 } }
    case 'RequestDeviceList':
      return { DeviceList: { Id: body.Id, Devices: fakeToys.filter(({ on }) => on).map(describe) } }
    case 'SensorReadCmd':
      return { SensorReading: { Id: body.Id, DeviceIndex: body.DeviceIndex, SensorIndex: body.SensorIndex, SensorType: 'Battery', Data: [80] } }
    case 'ScalarCmd': {
      const toy = fakeToys.find(({ index, on }) => on && index === body.DeviceIndex)

      if (!toy) return { Error: { Id: body.Id, ErrorMessage: 'No such device', ErrorCode: 4 } }
      for (const { Index, Scalar } of body.Scalars) if (Index in toy.output) toy.output[Index] = Scalar
      return { Ok: { Id: body.Id } }
    }
    case 'StopAllDevices':
      for (const toy of fakeToys) toy.output.fill(0)
      return { Ok: { Id: body.Id } }
    default:
      return { Ok: { Id: body.Id } }
  }
}

export const startFakeToys = () => {
  const server = new WebSocketServer({ port: TOYS_PORT, host: '127.0.0.1' })

  server.on('error', (error) => console.error(`Fake toys: ${error.message}`))
  server.on('connection', (socket) => {
    socket.on('message', (data) => socket.send(JSON.stringify(JSON.parse(String(data)).flatMap((message) => Object.entries(message).map(([kind, body]) => reply(kind, body))))))
    socket.on('close', () => {
      if (!server.clients.size) for (const toy of fakeToys) toy.output.fill(0)
    })
  })

  return {
    connected: () => server.clients.size > 0,
    toggle: (index) => {
      const toy = fakeToys.find((entry) => entry.index === index)

      if (!toy) return
      toy.on = !toy.on
      toy.output.fill(0)
      const message = toy.on ? { DeviceAdded: { Id: 0, ...describe(toy) } } : { DeviceRemoved: { Id: 0, DeviceIndex: index } }

      for (const client of server.clients) client.send(JSON.stringify([message]))
    }
  }
}
