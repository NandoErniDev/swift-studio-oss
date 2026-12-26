import SwiftUI

struct ProfileView: View {
    var body: some View {
        VStack(spacing: 12) {
            Image("person.crop.circle.fill")
                .foregroundStyle(.blue)
            Text("Alex")
                .font(.title)
                .bold()
            Text("MacBook Air M1")
                .foregroundStyle(.secondary)
        }
        .padding(20)
    }
}
